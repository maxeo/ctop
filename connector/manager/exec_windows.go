//go:build windows

package manager

import (
	"errors"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"time"
)

// errNoCLI is returned when neither the docker nor the podman CLI is found.
var errNoCLI = errors.New("cannot open a shell: neither the docker nor the podman command is in PATH; install one of them")

// exec runs cmd with "docker exec -it", or "podman exec -it" when only
// Podman is installed: on Windows ctop does not drive the console as a raw
// TTY itself.
func (dc *Docker) exec(cmd []string) error {
	cli := ""
	for _, name := range []string{"docker", "podman"} {
		if p, err := exec.LookPath(name); err == nil {
			cli = p
			break
		}
	}
	if cli == "" {
		return errNoCLI
	}
	// "--" keeps the container ID from being read as a flag
	args := append([]string{"exec", "-it", "--", dc.id}, cmd...)
	c := exec.Command(cli, args...)
	if os.Getenv("DOCKER_HOST") == "" && dc.client.Endpoint() != "" && strings.EqualFold(strings.TrimSuffix(filepath.Base(cli), ".exe"), "docker") {
		// the same engine ctop is connected to
		c.Env = append(os.Environ(), "DOCKER_HOST="+dc.client.Endpoint())
	}
	c.Stdin, c.Stdout, c.Stderr = os.Stdin, os.Stdout, os.Stderr
	start := time.Now()
	if err := c.Run(); err != nil {
		var ee *exec.ExitError
		if errors.As(err, &ee) {
			if e := execExitError(cmd, ee.ExitCode(), time.Since(start)); e != nil {
				return e
			}
			return nil // the shell's own exit status
		}
		return err
	}
	return nil
}
