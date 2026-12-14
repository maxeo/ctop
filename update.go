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
	releasesAPI      = "https://api.github.com/repos/" + updateRepo + "/releases?per_page=100"
	releasesFeedURL  = "https://github.com/" + updateRepo + "/releases.atom"
	releaseTagURL    = "https://github.com/" + updateRepo + "/releases/tag/v"
	installShURL     = "https://raw.githubusercontent.com/" + updateRepo + "/master/install.sh"
	installPs1URL    = "https://raw.githubusercontent.com/" + updateRepo + "/master/install.ps1"
)

var updateHTTP = &http.Client{Timeout: 60 * time.Second}

// runUpdate implements "ctop update [--check] [--beta] [--install VERSION]"
// and returns the exit code.
func runUpdate(args []string) int {
	fs := flag.NewFlagSet("update", flag.ContinueOnError)
	check := fs.Bool("check", false, "only tell whether a newer release exists")
	beta := fs.Bool("beta", false, "include beta releases (pre-releases)")
	install := fs.String("install", "", "install this exact `version`, also an older one (downgrade)")
	fs.Usage = func() {
		fmt.Fprintf(fs.Output(), "usage: ctop update [--check] [--beta] [--install VERSION]\n\n"+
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
	if *install != "" && (*check || *beta) {
		fmt.Fprintln(fs.Output(), "ctop update: --install cannot be used with --check or --beta")
		fs.Usage()
		return 2
	}

	current := strings.TrimPrefix(version, "v")
	var target string
	if *install != "" {
		target = strings.TrimPrefix(strings.TrimSpace(*install), "v")
		if err := releaseExists(target); err != nil {
			fmt.Fprintf(os.Stderr, "ctop update: cannot find release %s: %v\n", target, err)
			fmt.Fprintf(os.Stderr, "Releases: https://github.com/%s/releases\n", updateRepo)
			return 1
		}
		if target == current {
			fmt.Printf("ctop %s is already installed\n", current)
			return 0
		}
	} else {
		what := "latest release"
		find := latestVersion
		if *beta {
			what = "latest release, betas included"
			find = latestBetaVersion
		}
		latest, err := find()
		if err != nil {
			fmt.Fprintf(os.Stderr, "ctop update: cannot find the %s: %v\n", what, err)
			return 1
		}
		cmp, known := compareVersions(current, latest)
		switch {
		case known && cmp >= 0:
			fmt.Printf("ctop %s is up to date (%s: %s)\n", current, what, latest)
			return 0
		case *check && known:
			fmt.Printf("a new version of ctop is available: %s -> %s (run \"ctop update%s\")\n", current, latest, betaFlag(*beta))
			return 0
		case *check:
			fmt.Printf("this ctop is a development build (%s); the %s is %s\n", current, what, latest)
			return 0
		}
		target = latest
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

	fmt.Printf("updating ctop %s -> %s in %s\n", current, target, dir)
	if runtime.GOOS == "windows" {
		err = runInstaller(installPs1URL, "install.ps1", windowsInstallCmd(target, dir))
	} else {
		err = runInstaller(installShURL, "install.sh", unixInstallCmd(target, dir))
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

// latestBetaVersion returns the highest release, pre-releases included,
// without "v". It asks the GitHub API and, when that fails, reads the releases
// feed of github.com, which has no request limit.
func latestBetaVersion() (string, error) {
	resp, apiErr := httpGet(releasesAPI)
	if apiErr == nil {
		defer resp.Body.Close()
		var rels []struct {
			TagName string `json:"tag_name"`
			Draft   bool   `json:"draft"`
		}
		if err := json.NewDecoder(resp.Body).Decode(&rels); err == nil {
			var tags []string
			for _, r := range rels {
				if !r.Draft {
					tags = append(tags, strings.TrimPrefix(r.TagName, "v"))
				}
			}
			if v := newestVersion(tags); v != "" {
				return v, nil
			}
		}
	}
	feed, err := httpGet(releasesFeedURL)
	if err != nil {
		if apiErr != nil {
			return "", apiErr
		}
		return "", err
	}
	defer feed.Body.Close()
	body, err := io.ReadAll(io.LimitReader(feed.Body, 4<<20))
	if err != nil {
		return "", err
	}
	if v := newestVersion(tagsFromFeed(string(body))); v != "" {
		return v, nil
	}
	return "", errors.New("no release tag in the GitHub response")
}

// tagsFromFeed extracts the release tags, without "v", from the links
// ".../releases/tag/<tag>" of the github.com releases feed.
func tagsFromFeed(feed string) []string {
	var tags []string
	for _, part := range strings.Split(feed, "/releases/tag/")[1:] {
		end := strings.IndexAny(part, "\"'<> ")
		if end < 0 {
			end = len(part)
		}
		if tag := strings.TrimPrefix(part[:end], "v"); tag != "" {
			tags = append(tags, tag)
		}
	}
	return tags
}

// releaseExists tells whether the release "v<ver>" exists, from its page
// on github.com (no request limit there).
func releaseExists(ver string) error {
	if _, _, ok := parseVersion(ver); !ok {
		return fmt.Errorf("%q is not a version number (e.g. 0.8.20 or 0.9.0-beta1)", ver)
	}
	req, err := http.NewRequest(http.MethodHead, releaseTagURL+ver, nil)
	if err != nil {
		return err
	}
	req.Header.Set("User-Agent", "ctop-update")
	resp, err := updateHTTP.Do(req)
	if err != nil {
		return err
	}
	resp.Body.Close()
	if resp.StatusCode == http.StatusNotFound {
		return errors.New("no such release")
	}
	if resp.StatusCode != http.StatusOK {
		return fmt.Errorf("%s%s: %s", releaseTagURL, ver, resp.Status)
	}
	return nil
}

// compareVersions compares two "x.y.z[-pre]" versions: -1, 0 or 1. A
// pre-release comes before its release (0.9.0-beta1 < 0.9.0) and pre-releases
// compare their numbers as numbers (beta2 < beta10); a "+build" suffix is
// ignored. known is false when a version is not a release number, such as
// "dev-build" for a binary built without the release ldflags; such a build is
// always updated.
func compareVersions(a, b string) (cmp int, known bool) {
	pa, preA, okA := parseVersion(a)
	pb, preB, okB := parseVersion(b)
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
	switch {
	case preA == preB:
		return 0, true
	case preA == "":
		return 1, true
	case preB == "":
		return -1, true
	}
	return comparePreRelease(preA, preB), true
}

func parseVersion(s string) ([3]int, string, bool) {
	var v [3]int
	s = strings.TrimPrefix(strings.TrimSpace(s), "v")
	if i := strings.IndexByte(s, '+'); i >= 0 {
		s = s[:i]
	}
	pre := ""
	if i := strings.IndexByte(s, '-'); i >= 0 {
		s, pre = s[:i], s[i+1:]
	}
	parts := strings.Split(s, ".")
	if len(parts) == 0 || len(parts) > 3 {
		return v, "", false
	}
	for i, p := range parts {
		n, err := strconv.Atoi(p)
		if err != nil || n < 0 {
			return v, "", false
		}
		v[i] = n
	}
	return v, pre, true
}

// comparePreRelease compares two pre-release labels run by run: digits as
// numbers, everything else as text, so beta2 < beta10 and beta < rc.
func comparePreRelease(a, b string) int {
	for a != "" && b != "" {
		ra, restA := nextRun(a)
		rb, restB := nextRun(b)
		na, errA := strconv.Atoi(ra)
		nb, errB := strconv.Atoi(rb)
		switch {
		case errA == nil && errB == nil:
			if na != nb {
				if na < nb {
					return -1
				}
				return 1
			}
		case ra != rb:
			if ra < rb {
				return -1
			}
			return 1
		}
		a, b = restA, restB
	}
	switch {
	case a == b:
		return 0
	case a == "":
		return -1
	}
	return 1
}

// nextRun splits s after its first run of digits or of non-digits.
func nextRun(s string) (string, string) {
	digit := func(c byte) bool { return c >= '0' && c <= '9' }
	i := 1
	for i < len(s) && digit(s[i]) == digit(s[0]) {
		i++
	}
	return s[:i], s[i:]
}

// newestVersion returns the highest of the given versions, skipping those
// that are not release numbers; "" when there is none.
func newestVersion(versions []string) string {
	newest := ""
	for _, v := range versions {
		if _, _, ok := parseVersion(v); !ok {
			continue
		}
		if newest == "" {
			newest = v
		} else if cmp, _ := compareVersions(v, newest); cmp > 0 {
			newest = v
		}
	}
	return newest
}

func betaFlag(beta bool) string {
	if beta {
		return " --beta"
	}
	return ""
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
