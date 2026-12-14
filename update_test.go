package main

import (
	"os"
	"path/filepath"
	"reflect"
	"runtime"
	"strings"
	"testing"
)

func TestCompareVersions(t *testing.T) {
	tests := []struct {
		a, b  string
		cmp   int
		known bool
	}{
		{"0.8.15", "0.8.15", 0, true},
		{"0.8.15", "0.8.16", -1, true},
		{"0.8.16", "0.8.15", 1, true},
		{"0.8.9", "0.8.10", -1, true}, // numeric, not lexical
		{"0.9.0", "0.8.99", 1, true},
		{"1.0", "1.0.0", 0, true},
		{"v0.8.15", "0.8.15", 0, true},
		{"0.9.0-rc1", "0.9.0", -1, true}, // a pre-release comes before its release
		{"0.9.0", "0.9.0-beta1", 1, true},
		{"0.9.0-beta1", "0.8.20", 1, true},
		{"0.9.0-beta1", "0.9.0-beta2", -1, true},
		{"0.9.0-beta10", "0.9.0-beta2", 1, true}, // numeric, not lexical
		{"0.9.0-beta2", "0.9.0-rc1", -1, true},
		{"0.9.0-beta1", "0.9.0-beta1", 0, true},
		{"0.9.0-beta", "0.9.0-beta1", -1, true},
		{"0.9.0+abc", "0.9.0", 0, true},
		{"dev-build", "0.8.15", 0, false},
		{"dev-podman", "0.8.15", 0, false},
		{"", "0.8.15", 0, false},
		{"0.8.15", "latest", 0, false},
		{"1.2.3.4", "1.2.3", 0, false},
	}
	for _, tt := range tests {
		cmp, known := compareVersions(tt.a, tt.b)
		if cmp != tt.cmp || known != tt.known {
			t.Errorf("compareVersions(%q, %q) = %d, %v; want %d, %v", tt.a, tt.b, cmp, known, tt.cmp, tt.known)
		}
	}
}

func TestNewestVersion(t *testing.T) {
	for _, tt := range []struct {
		in   []string
		want string
	}{
		{[]string{"0.8.20", "0.9.0-beta1", "0.8.19"}, "0.9.0-beta1"},
		{[]string{"0.9.0-beta2", "0.9.0-beta10", "0.9.0-beta9"}, "0.9.0-beta10"},
		{[]string{"0.9.0-beta3", "0.9.0"}, "0.9.0"},
		{[]string{"nightly", "0.8.20"}, "0.8.20"},
		{[]string{"nightly"}, ""},
		{nil, ""},
	} {
		if got := newestVersion(tt.in); got != tt.want {
			t.Errorf("newestVersion(%q) = %q, want %q", tt.in, got, tt.want)
		}
	}
}

func TestTagsFromFeed(t *testing.T) {
	feed := `<feed><entry><link rel="alternate" type="text/html" href="https://github.com/maxeo/ctop/releases/tag/v0.9.0-beta1"/></entry>` +
		`<entry><link rel="alternate" type="text/html" href="https://github.com/maxeo/ctop/releases/tag/v0.8.20"/></entry></feed>`
	if got, want := tagsFromFeed(feed), []string{"0.9.0-beta1", "0.8.20"}; !reflect.DeepEqual(got, want) {
		t.Errorf("tagsFromFeed = %q, want %q", got, want)
	}
	if got := tagsFromFeed("<feed></feed>"); got != nil {
		t.Errorf("empty feed: %q", got)
	}
}

func TestTagFromURL(t *testing.T) {
	for u, want := range map[string]string{
		"https://github.com/maxeo/ctop/releases/tag/v0.8.15": "0.8.15",
		"https://github.com/maxeo/ctop/releases/tag/0.9.0":   "0.9.0",
		"https://github.com/maxeo/ctop/releases":             "",
		"":                                                   "",
	} {
		if got := tagFromURL(u); got != want {
			t.Errorf("tagFromURL(%q) = %q, want %q", u, got, want)
		}
	}
}

func TestInstallCmd(t *testing.T) {
	if got, want := unixInstallCmd("0.8.16", "/usr/local/bin"), []string{"--version", "0.8.16", "--dir", "/usr/local/bin"}; !reflect.DeepEqual(got, want) {
		t.Errorf("unixInstallCmd = %q, want %q", got, want)
	}
	got := windowsInstallCmd("0.8.16", `C:\Tools`)
	want := []string{"-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "{script}", "-Version", "0.8.16", "-Dir", `C:\Tools`, "-NoPath"}
	if !reflect.DeepEqual(got, want) {
		t.Errorf("windowsInstallCmd = %q, want %q", got, want)
	}
}

func TestManagedInstall(t *testing.T) {
	name := "ctop"
	if runtime.GOOS == "windows" {
		name = "ctop.exe"
	}
	dir := t.TempDir()
	if msg := managedInstall(filepath.Join(dir, name)); msg != "" {
		t.Errorf("plain install: %q", msg)
	}
	if msg := managedInstall("/opt/homebrew/Cellar/ctop/0.8.15/bin/ctop"); !strings.Contains(msg, "brew upgrade") {
		t.Errorf("homebrew install: %q", msg)
	}
	if msg := managedInstall(filepath.Join(dir, "ctop-0.8.15-linux-amd64")); !strings.Contains(msg, "not ctop") {
		t.Errorf("renamed binary: %q", msg)
	}
}

func TestCurrentExecutableResolvesSymlinks(t *testing.T) {
	exe, err := currentExecutable()
	if err != nil {
		t.Fatal(err)
	}
	if r, err := filepath.EvalSymlinks(exe); err != nil || r != exe {
		t.Errorf("currentExecutable = %q, resolved %q (%v)", exe, r, err)
	}
}

func TestDirWritable(t *testing.T) {
	dir := t.TempDir()
	if !dirWritable(dir) {
		t.Errorf("%s should be writable", dir)
	}
	if entries, _ := os.ReadDir(dir); len(entries) != 0 {
		t.Errorf("probe file left behind: %v", entries)
	}
	if dirWritable(filepath.Join(dir, "missing")) {
		t.Error("a missing directory is not writable")
	}
}
