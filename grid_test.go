package main

import (
	"errors"
	"testing"
	"time"

	"github.com/maxeo/ctop/connector"
)

func TestConnectingBriefly(t *testing.T) {
	if !connectingBriefly(&connector.ConnectingError{Start: time.Now().Add(-500 * time.Millisecond)}) {
		t.Error("a fresh attempt should not show the connecting screen yet")
	}
	if connectingBriefly(&connector.ConnectingError{Start: time.Now().Add(-3 * time.Second)}) {
		t.Error("after the grace period the connecting screen should show")
	}
	if connectingBriefly(errors.New("dial unix /run/podman/podman.sock: connect: no such file or directory")) {
		t.Error("a real error should show at once")
	}
}
