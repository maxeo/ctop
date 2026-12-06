package main

import (
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"time"
)

const (
	updateRepo       = "maxeo/ctop"
	latestReleaseAPI = "https://api.github.com/repos/" + updateRepo + "/releases/latest"
	latestReleaseURL = "https://github.com/" + updateRepo + "/releases/latest"
	installShURL     = "https://raw.githubusercontent.com/" + updateRepo + "/master/install.sh"
	installPs1URL    = "https://raw.githubusercontent.com/" + updateRepo + "/master/install.ps1"
)

var updateHTTP = &http.Client{Timeout: 60 * time.Second}

// runUpdate implements "ctop update [--check]" and returns the exit code.
func runUpdate(args []string) int {
	fs := flag.NewFlagSet("update", flag.ContinueOnError)
	check := fs.Bool("check", false, "only tell whether a newer release exists")
	fs.Usage = func() {
		fmt.Fprintf(fs.Output(), "usage: ctop update [--check]\n\n"+
			"Updates ctop to the latest GitHub release of %s with the official\n"+
			"installer (install.sh, or install.ps1 on Windows), in place of the\n"+
			"running binary.\n\noptions:\n", updateRepo)
		fs.PrintDefaults()
	}
	if err := fs.Parse(args); err != nil {
		if errors.Is(err, flag.ErrHelp) {
			return 0
		}
		return 2
	}
	if fs.NArg() > 0 {
		fs.Usage()
		return 2
	}

	latest, err := latestVersion()
	if err != nil {
		fmt.Fprintf(os.Stderr, "ctop update: cannot find the latest release: %v\n", err)
		return 1
	}
	current := strings.TrimPrefix(version, "v")
	cmp, known := compareVersions(current, latest)
	switch {
	case known && cmp >= 0:
		fmt.Printf("ctop %s is up to date (latest release: %s)\n", current, latest)
		return 0
	case *check && known:
		fmt.Printf("a new version of ctop is available: %s -> %s (run \"ctop update\")\n", current, latest)
		return 0
	case *check:
		fmt.Printf("this ctop is a development build (%s); the latest release is %s\n", current, latest)
		return 0
	}

	exe, err := currentExecutable()
	if err != nil {
		fmt.Fprintf(os.Stderr, "ctop update: cannot find the running binary: %v\n", err)
		return 1
	}
	dir := filepath.Dir(exe)
	if msg := managedInstall(exe); msg != "" {
		fmt.Fprintln(os.Stderr, "ctop update: "+msg)
		return 1
	}
	if !dirWritable(dir) {
		fmt.Fprintf(os.Stderr, "ctop update: %s is not writable by this user.\n", dir)
		if runtime.GOOS != "windows" {
			fmt.Fprintln(os.Stderr, "Run it again with the needed permissions:")
			fmt.Fprintf(os.Stderr, "  sudo %s update\n", exe)
		}
		return 1
	}

	fmt.Printf("updating ctop %s -> %s in %s\n", current, latest, dir)
	if runtime.GOOS == "windows" {
		err = runInstaller(installPs1URL, "install.ps1", windowsInstallCmd(latest, dir))
	} else {
		err = runInstaller(installShURL, "install.sh", unixInstallCmd(latest, dir))
	}
	if err != nil {
		fmt.Fprintf(os.Stderr, "ctop update: %v\n", err)
		fmt.Fprintf(os.Stderr, "Releases: https://github.com/%s/releases\n", updateRepo)
		return 1
	}
	return 0
}

// unixInstallCmd returns the install.sh arguments (after the script path).
func unixInstallCmd(ver, dir string) []string {
	return []string{"--version", ver, "--dir", dir}
}

// windowsInstallCmd returns the powershell arguments; "{script}" is replaced
// by the path of the downloaded installer.
func windowsInstallCmd(ver, dir string) []string {
	return []string{"-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "{script}",
		"-Version", ver, "-Dir", dir, "-NoPath"}
}

// runInstaller downloads the installer into a temporary file and runs it,
// with the terminal attached so its progress and messages show up.
func runInstaller(url, name string, args []string) error {
	tmp, err := os.MkdirTemp("", "ctop-update-")
	if err != nil {
		return err
	}
	defer os.RemoveAll(tmp)
	script := filepath.Join(tmp, name)
	if err := download(url, script); err != nil {
		return fmt.Errorf("download %s: %w", url, err)
	}

	var cmd *exec.Cmd
	if runtime.GOOS == "windows" {
		for i, a := range args {
			if a == "{script}" {
				args[i] = script
			}
		}
		cmd = exec.Command("powershell.exe", args...)
	} else {
		cmd = exec.Command("sh", append([]string{script}, args...)...)
	}
	// tells the installer that this is an update of a ctop already in use,
	// so it skips first-install notes (e.g. how to enable the Podman socket,
	// which under sudo would look at root's socket, not the user's)
	cmd.Env = append(os.Environ(), "CTOP_UPDATE=1")
	cmd.Stdin, cmd.Stdout, cmd.Stderr = os.Stdin, os.Stdout, os.Stderr
	if err := cmd.Run(); err != nil {
		return fmt.Errorf("%s failed: %w", name, err)
	}
	return nil
}

func download(url, path string) error {
	resp, err := httpGet(url)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	f, err := os.OpenFile(path, os.O_CREATE|os.O_WRONLY|os.O_TRUNC, 0o600)
	if err != nil {
		return err
	}
	if _, err := io.Copy(f, resp.Body); err != nil {
		f.Close()
		return err
	}
	return f.Close()
}

func httpGet(url string) (*http.Response, error) {
	req, err := http.NewRequest(http.MethodGet, url, nil)
	if err != nil {
		return nil, err
	}
	req.Header.Set("User-Agent", "ctop-update")
	resp, err := updateHTTP.Do(req)
	if err != nil {
		return nil, err
	}
	if resp.StatusCode != http.StatusOK {
		resp.Body.Close()
		return nil, fmt.Errorf("%s: %s", url, resp.Status)
	}
	return resp, nil
}

// latestVersion returns the tag of the latest release, without "v". It asks
// the GitHub API and, when that fails (e.g. its 60 requests per hour limit),
// reads the redirect of github.com/<repo>/releases/latest like install.sh.
func latestVersion() (string, error) {
	resp, apiErr := httpGet(latestReleaseAPI)
	if apiErr == nil {
		defer resp.Body.Close()
		var rel struct {
			TagName string `json:"tag_name"`
		}
		if err := json.NewDecoder(resp.Body).Decode(&rel); err == nil && rel.TagName != "" {
			return strings.TrimPrefix(rel.TagName, "v"), nil
		}
	}
	noRedirect := &http.Client{
		Timeout:       updateHTTP.Timeout,
		CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse },
	}
	req, err := http.NewRequest(http.MethodHead, latestReleaseURL, nil)
	if err != nil {
		return "", err
	}
	req.Header.Set("User-Agent", "ctop-update")
	r, err := noRedirect.Do(req)
	if err != nil {
		if apiErr != nil {
			return "", apiErr
		}
		return "", err
	}
	r.Body.Close()
	if tag := tagFromURL(r.Header.Get("Location")); tag != "" {
		return tag, nil
	}
	if apiErr != nil {
		return "", apiErr
	}
	return "", errors.New("no release tag in the GitHub response")
}

// tagFromURL extracts "0.8.15" from ".../releases/tag/v0.8.15".
func tagFromURL(u string) string {
	i := strings.LastIndex(u, "/tag/")
	if i < 0 {
		return ""
	}
	return strings.TrimPrefix(u[i+len("/tag/"):], "v")
}

// compareVersions compares two "x.y.z" versions: -1, 0 or 1. known is false
// when a version is not a release number, such as "dev-build" for a binary
// built without the release ldflags; such a build is always updated.
func compareVersions(a, b string) (cmp int, known bool) {
	pa, okA := parseVersion(a)
	pb, okB := parseVersion(b)
	if !okA || !okB {
		return 0, false
	}
	for i := range pa {
		switch {
		case pa[i] < pb[i]:
			return -1, true
		case pa[i] > pb[i]:
			return 1, true
		}
	}
	return 0, true
}

func parseVersion(s string) ([3]int, bool) {
	var v [3]int
	s = strings.TrimPrefix(strings.TrimSpace(s), "v")
	// ignore a pre-release or build suffix: 0.9.0-rc1, 0.9.0+abc
	if i := strings.IndexAny(s, "-+"); i >= 0 {
		s = s[:i]
	}
	parts := strings.Split(s, ".")
	if len(parts) == 0 || len(parts) > 3 {
		return v, false
	}
	for i, p := range parts {
		n, err := strconv.Atoi(p)
		if err != nil || n < 0 {
			return v, false
		}
		v[i] = n
	}
	return v, true
}

// currentExecutable is the path of the running binary, symlinks resolved, so
// the update replaces the real file.
func currentExecutable() (string, error) {
	exe, err := os.Executable()
	if err != nil {
		return "", err
	}
	if r, err := filepath.EvalSymlinks(exe); err == nil {
		exe = r
	}
	return exe, nil
}

// managedInstall returns a message when the binary belongs to a package
// manager or is not named ctop, so the installer would not replace it.
func managedInstall(exe string) string {
	slash := filepath.ToSlash(exe)
	if strings.Contains(slash, "/Cellar/") || strings.Contains(slash, "/linuxbrew/") {
		return "this ctop was installed by Homebrew: update it with \"brew upgrade\""
	}
	base := strings.TrimSuffix(strings.ToLower(filepath.Base(exe)), ".exe")
	if base != "ctop" {
		return fmt.Sprintf("the running binary is %s, not ctop: the installer writes %s; rename it or install with --dir",
			exe, filepath.Join(filepath.Dir(exe), installedName()))
	}
	return ""
}

func installedName() string {
	if runtime.GOOS == "windows" {
		return "ctop.exe"
	}
	return "ctop"
}

// dirWritable tells whether a file can be created in dir, as the installer
// must do to replace the binary.
func dirWritable(dir string) bool {
	f, err := os.CreateTemp(dir, ".ctop-update-*")
	if err != nil {
		return false
	}
	name := f.Name()
	f.Close()
	os.Remove(name)
	return true
}
