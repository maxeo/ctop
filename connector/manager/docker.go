package manager

import (
	"fmt"
	"time"

	api "github.com/fsouza/go-dockerclient"
)

type Docker struct {
	id     string
	client *api.Client
}

func NewDocker(client *api.Client, id string) *Docker {
	return &Docker{
		id:     id,
		client: client,
	}
}

// Exec runs cmd in the container with a terminal: through the engine API
// (exec_unix.go), so it works with Docker and Podman without their CLI, or
// with the docker/podman CLI on Windows (exec_windows.go).
func (dc *Docker) Exec(cmd []string) error { return dc.exec(cmd) }

// execExitError turns the exit code of an exec into an error when it means
// that the command could not run: 126 or 127 right away. After a longer
// session they are just the status of the last command typed in the shell.
func execExitError(cmd []string, code int, ran time.Duration) error {
	if ran >= time.Second {
		return nil
	}
	switch code {
	case 126:
		return fmt.Errorf("cannot run %s in the container (exit code 126)", cmd[0])
	case 127:
		return fmt.Errorf("%s not found in the container (exit code 127)", cmd[0])
	}
	return nil
}

func (dc *Docker) Start() error {
	c, err := dc.client.InspectContainerWithOptions(api.InspectContainerOptions{ID: dc.id})
	if err != nil {
		return fmt.Errorf("cannot inspect container: %v", err)
	}

	if err := dc.client.StartContainer(c.ID, c.HostConfig); err != nil {
		return fmt.Errorf("cannot start container: %v", err)
	}
	return nil
}

func (dc *Docker) Stop() error {
	if err := dc.client.StopContainer(dc.id, 3); err != nil {
		return fmt.Errorf("cannot stop container: %v", err)
	}
	return nil
}

func (dc *Docker) Remove() error {
	if err := dc.client.RemoveContainer(api.RemoveContainerOptions{ID: dc.id}); err != nil {
		return fmt.Errorf("cannot remove container: %v", err)
	}
	return nil
}

func (dc *Docker) Pause() error {
	if err := dc.client.PauseContainer(dc.id); err != nil {
		return fmt.Errorf("cannot pause container: %v", err)
	}
	return nil
}

func (dc *Docker) Unpause() error {
	if err := dc.client.UnpauseContainer(dc.id); err != nil {
		return fmt.Errorf("cannot unpause container: %v", err)
	}
	return nil
}

func (dc *Docker) Restart() error {
	if err := dc.client.RestartContainer(dc.id, 3); err != nil {
		return fmt.Errorf("cannot restart container: %v", err)
	}
	return nil
}

func (dc *Docker) Commit(repo, tag string) error {
	_, err := dc.client.CommitContainer(api.CommitContainerOptions{
		Container:  dc.id,
		Repository: repo,
		Tag:        tag,
	})
	if err != nil {
		return fmt.Errorf("cannot commit container: %v", err)
	}
	return nil
}
