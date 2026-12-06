package collector

import (
	"strings"
	"time"

	api "github.com/fsouza/go-dockerclient"
	"github.com/maxeo/ctop/models"
)

// Docker collector
type Docker struct {
	models.Metrics
	id         string
	client     *api.Client
	running    bool
	stream     chan models.Metrics
	done       chan bool
	lastCpu    float64
	lastSysCpu float64
	lastRead   time.Time

	// CPUFromWallClock computes the CPU share from the time between two
	// samples instead of system_cpu_usage. Podman's compatible API reports
	// there the CPU time the whole host spent busy, not its capacity as
	// Docker does, so the share would be of the busy time: a lone busy
	// container would show up to 100% on an otherwise idle host.
	CPUFromWallClock bool
}

func NewDocker(client *api.Client, id string) *Docker {
	return &Docker{
		Metrics: models.Metrics{},
		id:      id,
		client:  client,
	}
}

func (c *Docker) Start() {
	c.done = make(chan bool)
	c.stream = make(chan models.Metrics)
	stats := make(chan *api.Stats)

	go func() {
		opts := api.StatsOptions{
			ID:     c.id,
			Stats:  stats,
			Stream: true,
			Done:   c.done,
		}
		_ = c.client.Stats(opts)
		c.running = false
	}()

	go func() {
		defer close(c.stream)
		for s := range stats {
			c.ReadCPU(s)
			c.ReadMem(s)
			c.ReadNet(s)
			c.ReadIO(s)
			c.stream <- c.Metrics
		}
		log.Infof("collector stopped for container: %s", c.id)
	}()

	c.running = true
	log.Infof("collector started for container: %s", c.id)
}

func (c *Docker) Running() bool {
	return c.running
}

func (c *Docker) Stream() chan models.Metrics {
	return c.stream
}

func (c *Docker) Logs() LogCollector {
	return NewDockerLogs(c.id, c.client)
}

// Stop collector
func (c *Docker) Stop() {
	c.running = false
	c.done <- true
}

func (c *Docker) ReadCPU(stats *api.Stats) {
	ncpus := uint8(stats.CPUStats.OnlineCPUs)
	if ncpus == 0 {
		ncpus = uint8(len(stats.CPUStats.CPUUsage.PercpuUsage))
	}
	total := float64(stats.CPUStats.CPUUsage.TotalUsage)
	system := float64(stats.CPUStats.SystemCPUUsage)

	cpudiff := total - c.lastCpu
	syscpudiff := system - c.lastSysCpu

	c.NCpus = ncpus
	if c.CPUFromWallClock {
		c.CPUUtil = 0
		if !c.lastRead.IsZero() && stats.Read.After(c.lastRead) && ncpus > 0 {
			capacity := float64(stats.Read.Sub(c.lastRead).Nanoseconds()) * float64(ncpus)
			c.CPUUtil = percent(cpudiff, capacity)
		}
		c.lastRead = stats.Read
	} else {
		c.CPUUtil = percent(cpudiff, syscpudiff)
	}
	c.lastCpu = total
	c.lastSysCpu = system
	c.Pids = int(stats.PidsStats.Current)
}

func (c *Docker) ReadMem(stats *api.Stats) {
	c.MemUsage = int64(memUsage(stats))
	c.MemLimit = int64(stats.MemoryStats.Limit)
	c.MemPercent = percent(float64(c.MemUsage), float64(c.MemLimit))
}

func (c *Docker) ReadNet(stats *api.Stats) {
	var rx, tx int64
	for _, network := range stats.Networks {
		rx += int64(network.RxBytes)
		tx += int64(network.TxBytes)
	}
	c.NetRx, c.NetTx = rx, tx
}

func (c *Docker) ReadIO(stats *api.Stats) {
	var read, write int64
	for _, blk := range stats.BlkioStats.IOServiceBytesRecursive {
		// "Read"/"Write" on cgroup v1, "read"/"write" on cgroup v2
		if strings.EqualFold(blk.Op, "read") {
			read += int64(blk.Value)
		}
		if strings.EqualFold(blk.Op, "write") {
			write += int64(blk.Value)
		}
	}
	c.IOBytesRead, c.IOBytesWrite = read, write
}

// memUsage returns the memory used without the reclaimable page cache, as
// `docker stats` does: usage minus total_inactive_file on cgroup v1, minus
// inactive_file on cgroup v2. Podman's compatible API may send no breakdown
// at all, then usage is already the working set. The old "cache" field is the
// last resort, for daemons that send nothing else.
func memUsage(stats *api.Stats) uint64 {
	usage := stats.MemoryStats.Usage
	st := stats.MemoryStats.Stats
	for _, v := range []uint64{st.TotalInactiveFile, st.InactiveFile, st.Cache} {
		if v > 0 {
			if v < usage {
				return usage - v
			}
			return usage
		}
	}
	return usage
}
