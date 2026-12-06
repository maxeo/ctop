//go:build live

// Live check against a real engine, not run by `go test ./...`:
//
//	go test -tags live -run TestLive -v ./connector/                 # docker connector
//	CTOP_LIVE_CONNECTOR=podman go test -tags live -run TestLive -v ./connector/
//
// It lists the containers the connector finds and the metrics of the
// running ones after a few seconds of stats.
package connector

import (
	"os"
	"testing"
	"time"
)

func TestLive(t *testing.T) {
	kind := os.Getenv("CTOP_LIVE_CONNECTOR")
	if kind == "" {
		kind = "docker"
	}
	conn, err := enabled[kind]()
	if err != nil {
		t.Fatalf("%s connector: %v", kind, err)
	}
	// Podman sends a stats frame every 5 s: wait for two
	time.Sleep(12 * time.Second)

	n := 0
	conn.(*Docker).lock.RLock()
	defer conn.(*Docker).lock.RUnlock()
	for id, c := range conn.(*Docker).containers {
		n++
		t.Logf("%.12s %-12s %-8s health=%-9s image=%s ports=%q web=%q ips=%q",
			id, c.GetMeta("name"), c.GetMeta("state"), c.GetMeta("health"),
			c.GetMeta("image"), c.GetMeta("ports"), c.GetMeta("Web Port"), c.GetMeta("IPs"))
		if c.GetMeta("state") == "running" {
			m := c.Metrics
			t.Logf("    cpu=%d%% ncpus=%d mem=%d/%d (%d%%) net=%d/%d io=%d/%d pids=%d",
				m.CPUUtil, m.NCpus, m.MemUsage, m.MemLimit, m.MemPercent,
				m.NetRx, m.NetTx, m.IOBytesRead, m.IOBytesWrite, m.Pids)
		}
	}
	if n == 0 {
		t.Fatal("no containers found")
	}
}
