package connector

import (
	"strings"
	"testing"
	"time"
)

func TestConnectingError(t *testing.T) {
	setConnecting("unix:///run/user/1000/podman/podman.sock")
	defer setConnecting("")

	e := &ConnectingError{Start: time.Now()}
	if got := e.Error(); got != "connecting to unix:///run/user/1000/podman/podman.sock" {
		t.Errorf("fresh attempt: %q", got)
	}
	e = &ConnectingError{Start: time.Now().Add(-12 * time.Second)}
	got := e.Error()
	if !strings.Contains(got, "(12s)") || !strings.Contains(got, "socket activation") {
		t.Errorf("slow Podman attempt: %q", got)
	}
	setConnecting("unix:///var/run/docker.sock")
	e = &ConnectingError{Start: time.Now().Add(-5 * time.Second), Reconnect: true}
	got = e.Error()
	if !strings.HasPrefix(got, "connection lost, reconnecting to unix:///var/run/docker.sock (5s)") || strings.Contains(got, "Podman") {
		t.Errorf("docker reconnect: %q", got)
	}
}
