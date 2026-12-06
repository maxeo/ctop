package connector

import (
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	api "github.com/fsouza/go-dockerclient"
)

func TestClassifyEvent(t *testing.T) {
	tests := []struct {
		name string
		ev   api.APIEvents
		want containerEvent
	}{
		{"docker health", api.APIEvents{Type: "container", Action: "health_status: unhealthy"}, containerEvent{eventHealth, "unhealthy"}},
		{"podman health", api.APIEvents{Type: "container", Action: "health_status",
			Actor: api.APIActor{Attributes: map[string]string{"health_status": "healthy"}}}, containerEvent{eventHealth, "healthy"}},
		{"podman health without status", api.APIEvents{Type: "container", Action: "health_status"}, containerEvent{}},
		{"create", api.APIEvents{Type: "container", Action: "create"}, containerEvent{op: eventRefresh}},
		{"rename", api.APIEvents{Type: "container", Action: "rename"}, containerEvent{op: eventRefresh}},
		{"docker destroy", api.APIEvents{Type: "container", Action: "destroy"}, containerEvent{op: eventDelete}},
		{"podman remove", api.APIEvents{Type: "container", Action: "remove"}, containerEvent{op: eventDelete}},
		{"die", api.APIEvents{Type: "container", Action: "die"}, containerEvent{eventStatus, "exited"}},
		{"podman died", api.APIEvents{Type: "container", Action: "died"}, containerEvent{eventStatus, "exited"}},
		{"start", api.APIEvents{Type: "container", Action: "start"}, containerEvent{eventStatus, "running"}},
		{"pause", api.APIEvents{Type: "container", Action: "pause"}, containerEvent{eventStatus, "paused"}},
		{"status only", api.APIEvents{Status: "stop"}, containerEvent{eventStatus, "exited"}},
		{"exec ignored", api.APIEvents{Type: "container", Action: "exec_start: sh"}, containerEvent{}},
		{"image ignored", api.APIEvents{Type: "image", Action: "remove"}, containerEvent{}},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			ev := tt.ev
			if got := classifyEvent(&ev); got != tt.want {
				t.Errorf("classifyEvent = %+v, want %+v", got, tt.want)
			}
		})
	}
}

// fakePodman serves the parts of the Docker-compatible API of Podman that
// the connector uses, with the payload shapes Podman sends.
type fakePodman struct {
	events    chan string
	done      chan struct{}
	pingDelay time.Duration // a service still starting (socket activation)
}

func (f *fakePodman) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	// Podman also accepts a /v1.41 style prefix; the client sends none here
	p := r.URL.Path
	switch {
	case p == "/_ping":
		time.Sleep(f.pingDelay)
		w.Header().Set("Libpod-API-Version", "5.4.2")
		fmt.Fprint(w, "OK")
	case p == "/info", p == "/version":
		// slow on Podman (runs "podman info"): the connector must not need them
		w.WriteHeader(http.StatusInternalServerError)
	case p == "/containers/json":
		fmt.Fprint(w, `[
			{"Id":"aaa","Names":["/web"],"Image":"nginx","State":"exited","Status":"Exited (0)"},
			{"Id":"bbb","Names":["/db"],"Image":"redis","State":"exited","Status":"Exited (0)"}]`)
	case strings.HasPrefix(p, "/containers/") && strings.HasSuffix(p, "/json"):
		id := strings.TrimSuffix(strings.TrimPrefix(p, "/containers/"), "/json")
		name := map[string]string{"aaa": "web", "bbb": "db"}[id]
		if name == "" {
			w.WriteHeader(http.StatusNotFound)
			fmt.Fprintf(w, `{"cause":"no such container","message":"no container with name or ID %q found: no such container","response":404}`, id)
			return
		}
		// Podman: no Health object without a healthcheck, ports as a map
		fmt.Fprintf(w, `{"Id":%q,"Name":"/%s","Created":"2026-12-06T10:00:00Z","RestartCount":0,
			"State":{"Status":"exited","Running":false,"StartedAt":"2026-12-06T10:00:01Z","FinishedAt":"2026-12-06T10:05:00Z"},
			"Config":{"Image":"docker.io/library/nginx:latest","Env":["PATH=/usr/bin"]},
			"HostConfig":{},
			"NetworkSettings":{"Ports":{"80/tcp":[{"HostIp":"","HostPort":"8080"}]},
				"Networks":{"podman":{"IPAddress":"10.88.0.2"}}}}`, id, name)
	case p == "/events":
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusOK)
		w.(http.Flusher).Flush()
		for {
			select {
			case e := <-f.events:
				fmt.Fprintln(w, e)
				w.(http.Flusher).Flush()
			case <-r.Context().Done():
				return
			case <-f.done:
				return
			}
		}
	default:
		w.WriteHeader(http.StatusNotFound)
	}
}

func TestPodmanConnector(t *testing.T) {
	// the first answer comes late, like a Podman service started by socket
	// activation on a slow device: the connector must wait, not fail
	fake := &fakePodman{events: make(chan string, 4), done: make(chan struct{}), pingDelay: 2 * time.Second}
	srv := httptest.NewServer(fake)
	// the client hijacks the events connection: end it before Close
	defer func() {
		close(fake.done)
		srv.CloseClientConnections()
		srv.Close()
	}()

	t.Setenv("CONTAINER_HOST", "tcp://"+strings.TrimPrefix(srv.URL, "http://"))
	conn, err := NewPodman()
	if err != nil {
		t.Fatalf("NewPodman: %v", err)
	}

	waitFor(t, "both containers inspected", func() bool {
		for _, id := range []string{"aaa", "bbb"} {
			if c, ok := conn.Get(id); !ok || c.GetMeta("image") == "" {
				return false
			}
		}
		return true
	})
	c, ok := conn.Get("aaa")
	if !ok {
		t.Fatal("container aaa not found")
	}
	if got := c.GetMeta("name"); got != "web" {
		t.Errorf("name = %q, want web", got)
	}
	if got := c.GetMeta("IPs"); got != "podman:10.88.0.2" {
		t.Errorf("IPs = %q", got)
	}
	if got := c.GetMeta("Web Port"); got != "localhost:8080" {
		t.Errorf("Web Port = %q", got)
	}

	// Podman sends "remove" where Docker sends "destroy"
	ev, _ := json.Marshal(map[string]any{
		"status": "remove", "id": "bbb", "Type": "container", "Action": "remove",
		"Actor": map[string]any{"ID": "bbb", "Attributes": map[string]string{"name": "db"}},
		"time":  time.Now().Unix(), "timeNano": time.Now().UnixNano(),
	})
	fake.events <- string(ev)
	waitFor(t, "removed container dropped", func() bool {
		_, ok := conn.Get("bbb")
		return !ok
	})
}

func waitFor(t *testing.T, what string, cond func() bool) {
	t.Helper()
	deadline := time.Now().Add(5 * time.Second)
	for time.Now().Before(deadline) {
		if cond() {
			return
		}
		time.Sleep(20 * time.Millisecond)
	}
	t.Fatalf("timed out waiting for: %s", what)
}
