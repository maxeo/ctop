//go:build !windows

package manager

import (
	"errors"
	"fmt"
	"io"
	"os"
	"os/signal"
	"syscall"
	"time"

	api "github.com/fsouza/go-dockerclient"
	"golang.org/x/term"
)

// exec runs cmd through the exec API of the engine (POST
// /containers/{id}/exec, then /exec/{id}/start with the connection hijacked
// as a raw TTY), on the socket ctop is connected to: Docker or Podman,
// rootless included, with no CLI needed.
func (dc *Docker) exec(cmd []string) error {
	env := []string{}
	if t := os.Getenv("TERM"); t != "" {
		env = append(env, "TERM="+t)
	}
	ex, err := dc.client.CreateExec(api.CreateExecOptions{
		Container:    dc.id,
		Cmd:          cmd,
		Env:          env,
		AttachStdin:  true,
		AttachStdout: true,
		AttachStderr: true,
		Tty:          true,
	})
	if err != nil {
		return fmt.Errorf("cannot open a shell: %w", err)
	}

	// Input comes from the terminal opened again, not from os.Stdin: when the
	// shell exits the hijack closes its input to stop copying, and closing a
	// separate (pollable) file ends the pending read without closing stdin or
	// leaving a reader that would steal the next key from the TUI.
	tty, err := os.OpenFile("/dev/tty", os.O_RDWR|syscall.O_NONBLOCK, 0)
	if err != nil {
		return fmt.Errorf("cannot open the terminal: %w", err)
	}
	defer tty.Close()

	inFd := int(os.Stdin.Fd())
	if term.IsTerminal(inFd) {
		old, err := term.MakeRaw(inFd)
		if err != nil {
			return fmt.Errorf("cannot set the terminal to raw mode: %w", err)
		}
		defer func() { _ = term.Restore(inFd, old) }()
	}

	resize := func() {
		if w, h, err := term.GetSize(int(os.Stdout.Fd())); err == nil && w > 0 && h > 0 {
			_ = dc.client.ResizeExecTTY(ex.ID, h, w)
		}
	}
	winch := make(chan os.Signal, 1)
	signal.Notify(winch, syscall.SIGWINCH)
	defer signal.Stop(winch)

	start := time.Now()
	success := make(chan struct{})
	done := make(chan error, 1)
	go func() {
		done <- dc.client.StartExec(ex.ID, api.StartExecOptions{
			InputStream:  closedIsEOF{f: tty},
			OutputStream: os.Stdout,
			ErrorStream:  os.Stderr,
			Tty:          true,
			RawTerminal:  true,
			Success:      success,
		})
	}()

	started := false
	for {
		select {
		case <-success:
			if !started {
				started = true
				success <- struct{}{} // let the hijack go on
				resize()
			}
		case <-winch:
			resize()
		case err := <-done:
			if err != nil {
				return fmt.Errorf("shell: %w", err)
			}
			if insp, ierr := dc.client.InspectExec(ex.ID); ierr == nil {
				return execExitError(cmd, insp.ExitCode, time.Since(start))
			}
			return nil
		}
	}
}

// closedIsEOF ends the input copy quietly: the hijack closes the input when
// the shell's output ends, and the pending read then fails with "file
// already closed", which is the normal end of the session, not an error.
// The file is a field, not embedded: an embedded *os.File would expose
// WriteTo, which io.Copy prefers to Read.
type closedIsEOF struct{ f *os.File }

func (c closedIsEOF) Read(p []byte) (int, error) {
	n, err := c.f.Read(p)
	if errors.Is(err, os.ErrClosed) {
		err = io.EOF
	}
	return n, err
}

func (c closedIsEOF) Close() error { return c.f.Close() }
