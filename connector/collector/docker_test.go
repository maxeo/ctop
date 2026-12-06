package collector

import (
	"encoding/json"
	"testing"

	api "github.com/fsouza/go-dockerclient"
)

// stats frames as sent by the Docker-compatible API of Podman (rootless,
// cgroup v2): lowercase blkio ops, no memory breakdown
const podmanStats1 = `{
 "read":"2026-12-06T10:00:01Z","preread":"2026-12-06T10:00:00Z",
 "pids_stats":{"current":3},
 "blkio_stats":{"io_service_bytes_recursive":[
   {"major":179,"minor":0,"op":"read","value":4096},
   {"major":179,"minor":0,"op":"write","value":8192}]},
 "num_procs":0,
 "cpu_stats":{"cpu_usage":{"total_usage":1000000000,"usage_in_kernelmode":400000000,"usage_in_usermode":600000000},
   "system_cpu_usage":100000000000,"online_cpus":1,"throttling_data":{}},
 "precpu_stats":{"cpu_usage":{"total_usage":0},"system_cpu_usage":0,"online_cpus":1},
 "memory_stats":{"usage":20971520,"max_usage":0,"limit":448790528},
 "name":"/web","id":"aaa",
 "networks":{"eth0":{"rx_bytes":1500,"rx_packets":10,"tx_bytes":500,"tx_packets":5}}
}`

// 5 s later (Podman's stream interval); system_cpu_usage grew only by the
// busy time of the host, not by 5 s of capacity
const podmanStats2 = `{
 "read":"2026-12-06T10:00:06Z",
 "cpu_stats":{"cpu_usage":{"total_usage":2250000000},"system_cpu_usage":101300000000,"online_cpus":1},
 "memory_stats":{"usage":20971520,"limit":448790528}
}`

// Docker on cgroup v2: inactive_file in the breakdown, lowercase ops
const dockerV2Stats = `{
 "blkio_stats":{"io_service_bytes_recursive":[{"op":"read","value":100},{"op":"write","value":200}]},
 "cpu_stats":{"cpu_usage":{"total_usage":5},"system_cpu_usage":10,"online_cpus":4},
 "memory_stats":{"usage":100000000,"limit":1000000000,"stats":{"inactive_file":30000000,"file":40000000,"anon":50000000}}
}`

// Docker on cgroup v1: capitalised ops, total_inactive_file and cache
const dockerV1Stats = `{
 "blkio_stats":{"io_service_bytes_recursive":[{"op":"Read","value":10},{"op":"Write","value":20},{"op":"Total","value":30}]},
 "memory_stats":{"usage":100000000,"limit":1000000000,"stats":{"cache":40000000,"total_inactive_file":25000000}}
}`

func decodeStats(t *testing.T, s string) *api.Stats {
	t.Helper()
	var st api.Stats
	if err := json.Unmarshal([]byte(s), &st); err != nil {
		t.Fatal(err)
	}
	return &st
}

func read(c *Docker, st *api.Stats) {
	c.ReadCPU(st)
	c.ReadMem(st)
	c.ReadNet(st)
	c.ReadIO(st)
}

func TestReadPodmanStats(t *testing.T) {
	c := NewDocker(nil, "aaa")
	c.CPUFromWallClock = true
	read(c, decodeStats(t, podmanStats1))
	if c.CPUUtil != 0 {
		t.Errorf("first sample cpu = %d%%, want 0", c.CPUUtil)
	}
	if c.MemUsage != 20971520 || c.MemLimit != 448790528 || c.MemPercent != 5 {
		t.Errorf("mem = %d/%d (%d%%)", c.MemUsage, c.MemLimit, c.MemPercent)
	}
	if c.IOBytesRead != 4096 || c.IOBytesWrite != 8192 {
		t.Errorf("io = %d/%d, want 4096/8192", c.IOBytesRead, c.IOBytesWrite)
	}
	if c.NetRx != 1500 || c.NetTx != 500 {
		t.Errorf("net = %d/%d", c.NetRx, c.NetTx)
	}
	if c.Pids != 3 || c.NCpus != 1 {
		t.Errorf("pids = %d, ncpus = %d", c.Pids, c.NCpus)
	}

	// 1.25 s of CPU over 5 s on 1 CPU
	read(c, decodeStats(t, podmanStats2))
	if c.CPUUtil != 25 {
		t.Errorf("cpu = %d%%, want 25%%", c.CPUUtil)
	}
}

func TestReadDockerStats(t *testing.T) {
	c := NewDocker(nil, "x")
	read(c, decodeStats(t, dockerV2Stats))
	if c.CPUUtil != 50 || c.NCpus != 4 {
		t.Errorf("cpu = %d%% on %d cpus, want 50%% on 4 (system_cpu_usage)", c.CPUUtil, c.NCpus)
	}
	if c.MemUsage != 70000000 {
		t.Errorf("cgroup v2 mem = %d, want 70000000 (usage - inactive_file)", c.MemUsage)
	}
	if c.IOBytesRead != 100 || c.IOBytesWrite != 200 {
		t.Errorf("cgroup v2 io = %d/%d, want 100/200", c.IOBytesRead, c.IOBytesWrite)
	}

	c = NewDocker(nil, "y")
	read(c, decodeStats(t, dockerV1Stats))
	if c.MemUsage != 75000000 {
		t.Errorf("cgroup v1 mem = %d, want 75000000 (usage - total_inactive_file)", c.MemUsage)
	}
	if c.IOBytesRead != 10 || c.IOBytesWrite != 20 {
		t.Errorf("cgroup v1 io = %d/%d, want 10/20", c.IOBytesRead, c.IOBytesWrite)
	}
}

func TestMemUsageNoUnderflow(t *testing.T) {
	st := &api.Stats{}
	st.MemoryStats.Usage = 100
	st.MemoryStats.Stats.Cache = 500
	if got := memUsage(st); got != 100 {
		t.Errorf("memUsage = %d, want 100", got)
	}
}
