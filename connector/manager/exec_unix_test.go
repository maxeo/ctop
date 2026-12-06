//go:build !windows

package manager

import (
	"io"
	"os"
	"testing"
)

func TestClosedIsEOF(t *testing.T) {
	r, w, err := os.Pipe()
	if err != nil {
		t.Fatal(err)
	}
	defer w.Close()
	in := closedIsEOF{f: r}
	done := make(chan error, 1)
	go func() {
		// the way the hijack copies the input
		_, err := io.Copy(io.Discard, in)
		done <- err
	}()
	_ = in.Close() // what the hijack does when the output ends
	if err := <-done; err != nil {
		t.Errorf("copy after close = %v, want a clean end", err)
	}
}
