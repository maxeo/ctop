package connector

import (
	"fmt"
	"os"
	"path"
	"runtime"
	"strings"
)

const (
	dockerSocket     = "/var/run/docker.sock"
	podmanRootSocket = "/run/podman/podman.sock"
)

// endpointEnv is what endpoint resolution reads from the system; tests
// replace it with a fake.
type endpointEnv struct {
	goos     string
	uid      int
	getenv   func(string) string
	isSocket func(string) bool
}

func systemEndpointEnv() endpointEnv {
	return endpointEnv{
		goos:   runtime.GOOS,
		uid:    os.Getuid(),
		getenv: os.Getenv,
		isSocket: func(p string) bool {
			fi, err := os.Stat(p)
			return err == nil && fi.Mode()&os.ModeSocket != 0
		},
	}
}

// podmanSockets lists the sockets of the Podman API service
// (podman.socket), in the order they are tried: the rootless socket of the
// current user first, the rootful one last. Root tries the rootful one first.
func (e endpointEnv) podmanSockets() []string {
	var socks []string
	if e.uid == 0 {
		socks = append(socks, podmanRootSocket)
	}
	if d := e.getenv("XDG_RUNTIME_DIR"); d != "" {
		socks = append(socks, path.Join(d, "podman", "podman.sock"))
	}
	if e.uid > 0 {
		socks = append(socks, fmt.Sprintf("/run/user/%d/podman/podman.sock", e.uid))
	}
	if e.uid != 0 {
		socks = append(socks, podmanRootSocket)
	}
	return dedupe(socks)
}

// dockerSockets lists the local Docker sockets: the system one, then the
// rootless one of the current user.
func (e endpointEnv) dockerSockets() []string {
	socks := []string{dockerSocket}
	if d := e.getenv("XDG_RUNTIME_DIR"); d != "" {
		socks = append(socks, path.Join(d, "docker.sock"))
	}
	return dedupe(socks)
}

func (e endpointEnv) firstSocket(socks []string) string {
	for _, s := range socks {
		if e.isSocket(s) {
			return "unix://" + s
		}
	}
	return ""
}

// resolveEndpoint returns the API endpoint for the "docker" or "podman"
// connector. An empty endpoint means "use DOCKER_HOST, DOCKER_TLS_VERIFY and
// DOCKER_CERT_PATH as the Docker client does" (default socket included).
//
// docker: DOCKER_HOST, then the local Docker socket, then CONTAINER_HOST,
// then a Podman socket, so a host with only Podman works without options.
// podman: CONTAINER_HOST, then DOCKER_HOST, then a Podman socket.
func resolveEndpoint(kind string, e endpointEnv) (string, error) {
	containerHost := e.getenv("CONTAINER_HOST")
	if containerHost != "" {
		if err := checkContainerHost(containerHost); err != nil {
			return "", err
		}
	}

	switch kind {
	case "podman":
		if containerHost != "" {
			return containerHost, nil
		}
		if e.getenv("DOCKER_HOST") != "" {
			return "", nil
		}
		if e.goos == "linux" {
			if s := e.firstSocket(e.podmanSockets()); s != "" {
				return s, nil
			}
		}
		return "", fmt.Errorf("no Podman API socket found (tried %s); enable it with \"systemctl --user enable --now podman.socket\" (rootless) or \"systemctl enable --now podman.socket\" (root), or set CONTAINER_HOST",
			strings.Join(e.podmanSockets(), ", "))
	default: // docker
		if e.getenv("DOCKER_HOST") != "" || e.goos != "linux" {
			return "", nil
		}
		if s := e.firstSocket(e.dockerSockets()); s != "" {
			if s == "unix://"+dockerSocket {
				return "", nil
			}
			return s, nil
		}
		if containerHost != "" {
			return containerHost, nil
		}
		if s := e.firstSocket(e.podmanSockets()); s != "" {
			return s, nil
		}
		// nothing found: let the client fail on the default socket, the
		// connector retries until one appears
		return "", nil
	}
}

// checkContainerHost rejects the CONTAINER_HOST schemes the Docker client
// cannot speak, such as the ssh:// used by podman --remote.
func checkContainerHost(h string) error {
	switch {
	case strings.HasPrefix(h, "unix://"), strings.HasPrefix(h, "tcp://"),
		strings.HasPrefix(h, "http://"), strings.HasPrefix(h, "https://"):
		return nil
	}
	return fmt.Errorf("CONTAINER_HOST=%q is not supported: use a unix:// or tcp:// address (ssh:// is not)", h)
}

func dedupe(a []string) []string {
	seen := make(map[string]bool, len(a))
	out := a[:0]
	for _, s := range a {
		if !seen[s] {
			seen[s] = true
			out = append(out, s)
		}
	}
	return out
}
