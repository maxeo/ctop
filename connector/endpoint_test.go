package connector

import (
	"strings"
	"testing"
)

func fakeEnv(goos string, uid int, vars map[string]string, sockets ...string) endpointEnv {
	return endpointEnv{
		goos:   goos,
		uid:    uid,
		getenv: func(k string) string { return vars[k] },
		isSocket: func(p string) bool {
			for _, s := range sockets {
				if s == p {
					return true
				}
			}
			return false
		},
	}
}

func TestResolveEndpoint(t *testing.T) {
	rootless := map[string]string{"XDG_RUNTIME_DIR": "/run/user/1000"}
	tests := []struct {
		name string
		kind string
		env  endpointEnv
		want string
		err  string
	}{
		{
			name: "docker socket present: client default",
			kind: "docker",
			env:  fakeEnv("linux", 1000, rootless, "/var/run/docker.sock", "/run/user/1000/podman/podman.sock"),
			want: "",
		},
		{
			name: "DOCKER_HOST wins for docker",
			kind: "docker",
			env:  fakeEnv("linux", 1000, map[string]string{"DOCKER_HOST": "tcp://h:2375"}, "/run/user/1000/podman/podman.sock"),
			want: "",
		},
		{
			name: "rootless docker socket",
			kind: "docker",
			env:  fakeEnv("linux", 1000, rootless, "/run/user/1000/docker.sock"),
			want: "unix:///run/user/1000/docker.sock",
		},
		{
			name: "only rootless podman: docker falls back to it",
			kind: "docker",
			env:  fakeEnv("linux", 1000, rootless, "/run/user/1000/podman/podman.sock"),
			want: "unix:///run/user/1000/podman/podman.sock",
		},
		{
			name: "rootless podman without XDG_RUNTIME_DIR",
			kind: "docker",
			env:  fakeEnv("linux", 1000, nil, "/run/user/1000/podman/podman.sock"),
			want: "unix:///run/user/1000/podman/podman.sock",
		},
		{
			name: "root with only podman",
			kind: "docker",
			env:  fakeEnv("linux", 0, nil, "/run/podman/podman.sock"),
			want: "unix:///run/podman/podman.sock",
		},
		{
			name: "CONTAINER_HOST before probing podman for docker",
			kind: "docker",
			env:  fakeEnv("linux", 1000, map[string]string{"CONTAINER_HOST": "unix:///tmp/p.sock"}, "/run/user/1000/podman/podman.sock"),
			want: "unix:///tmp/p.sock",
		},
		{
			name: "nothing found: client default, retried",
			kind: "docker",
			env:  fakeEnv("linux", 1000, rootless),
			want: "",
		},
		{
			name: "not linux: client default",
			kind: "docker",
			env:  fakeEnv("windows", -1, nil),
			want: "",
		},
		{
			name: "podman prefers the rootless socket over docker",
			kind: "podman",
			env:  fakeEnv("linux", 1000, rootless, "/var/run/docker.sock", "/run/user/1000/podman/podman.sock", "/run/podman/podman.sock"),
			want: "unix:///run/user/1000/podman/podman.sock",
		},
		{
			name: "podman as root prefers the rootful socket",
			kind: "podman",
			env:  fakeEnv("linux", 0, map[string]string{"XDG_RUNTIME_DIR": "/run/user/0"}, "/run/user/0/podman/podman.sock", "/run/podman/podman.sock"),
			want: "unix:///run/podman/podman.sock",
		},
		{
			name: "podman: CONTAINER_HOST first",
			kind: "podman",
			env:  fakeEnv("linux", 1000, map[string]string{"CONTAINER_HOST": "tcp://pi:8080", "DOCKER_HOST": "unix:///x"}, "/run/user/1000/podman/podman.sock"),
			want: "tcp://pi:8080",
		},
		{
			name: "podman: DOCKER_HOST next",
			kind: "podman",
			env:  fakeEnv("linux", 1000, map[string]string{"DOCKER_HOST": "unix:///x"}, "/run/user/1000/podman/podman.sock"),
			want: "",
		},
		{
			name: "podman: no socket",
			kind: "podman",
			env:  fakeEnv("linux", 1000, rootless, "/var/run/docker.sock"),
			err:  "systemctl --user enable --now podman.socket",
		},
		{
			name: "ssh CONTAINER_HOST rejected",
			kind: "podman",
			env:  fakeEnv("linux", 1000, map[string]string{"CONTAINER_HOST": "ssh://core@host/run/podman/podman.sock"}),
			err:  "not supported",
		},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			got, err := resolveEndpoint(tt.kind, tt.env)
			if tt.err != "" {
				if err == nil || !strings.Contains(err.Error(), tt.err) {
					t.Fatalf("error = %v, want one containing %q", err, tt.err)
				}
				return
			}
			if err != nil {
				t.Fatalf("unexpected error: %v", err)
			}
			if got != tt.want {
				t.Errorf("endpoint = %q, want %q", got, tt.want)
			}
		})
	}
}
