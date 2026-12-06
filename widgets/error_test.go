package widgets

import (
	"strings"
	"testing"
)

// termbox is not initialised in tests, so the terminal size is 0x0: the view
// must not get a negative size (termui panicked with "makeslice: cap out of
// range" drawing the border label).
func TestErrorViewZeroTerminal(t *testing.T) {
	w := NewErrorView()
	w.Resize()
	if w.Width < minErrWidth || w.Height < minErrHeight {
		t.Fatalf("size %dx%d below the minimum", w.Width, w.Height)
	}
	w.Append("connection refused")
	_ = w.Buffer()
}

func TestErrorViewSetReplacesSameKey(t *testing.T) {
	w := NewErrorView()
	w.Set("connecting 1", "connecting to unix:///run/user/1000/podman/podman.sock (2s)")
	w.Set("connecting 1", "connecting to unix:///run/user/1000/podman/podman.sock (3s)")
	if n := len(w.lines); n != 2 {
		t.Fatalf("lines = %d, want 2 (one message + blank)", n)
	}
	if !strings.HasSuffix(w.lines[0], "(3s)") {
		t.Errorf("line = %q, want the updated message", w.lines[0])
	}
	w.Set("refused", "connection refused (retrying in 3s)")
	if n := len(w.lines); n != 4 {
		t.Fatalf("lines = %d, want 4 after a new message", n)
	}
}
