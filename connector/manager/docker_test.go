package manager

import (
	"strings"
	"testing"
	"time"
)

func TestExecExitError(t *testing.T) {
	sh := []string{"sh", "-c", "exec bash -l"}
	if err := execExitError(sh, 127, 100*time.Millisecond); err == nil || !strings.Contains(err.Error(), "sh not found") {
		t.Errorf("127 right away: %v", err)
	}
	if err := execExitError(sh, 126, 100*time.Millisecond); err == nil || !strings.Contains(err.Error(), "cannot run sh") {
		t.Errorf("126 right away: %v", err)
	}
	// after a session, 127 is the status of the last command typed
	if err := execExitError(sh, 127, 30*time.Second); err != nil {
		t.Errorf("127 after a session: %v", err)
	}
	for _, code := range []int{0, 1, 130} {
		if err := execExitError(sh, code, 100*time.Millisecond); err != nil {
			t.Errorf("exit %d: %v", code, err)
		}
	}
}
