package compact

import (
	"fmt"

	"github.com/maxeo/ctop/config"
	"github.com/maxeo/ctop/models"

	ui "github.com/gizak/termui"
)

var (
	allCols = map[string]NewCompactColFn{
		"status":   NewStatus,
		"name":     NewNameCol,
		"id":       NewCIDCol,
		"image":    NewImageCol,
		"ports":    NewPortsCol,
		"IPs":      NewIpsCol,
		"created":  NewCreatedCol,
		"cpu":      NewCPUCol,
		"cpus":     NewCpuScaledCol,
		"mem":      NewMemCol,
		"net":      NewNetCol,
		"io":       NewIOCol,
		"size":     NewSizeCol,
		"vsize":    NewVSizeCol,
		"pids":     NewPIDCol,
		"uptime":   NewUptimeCol,
		"health":   NewHealthCol,
		"restarts": NewRestartsCol,
	}
)

type NewCompactColFn func() CompactCol

func newRowWidgets() []CompactCol {
	enabled := config.EnabledColumns()
	cols := make([]CompactCol, len(enabled))

	for n, name := range enabled {
		wFn, ok := allCols[name]
		if !ok {
			panic(fmt.Sprintf("no such widget name: %s", name))
		}
		cols[n] = wFn()
	}

	return cols
}

type CompactCol interface {
	ui.GridBufferer
	Reset()
	Header() string  // header text to display for column
	FixedWidth() int // fixed width size. if == 0, width is automatically calculated
	Highlight()
	UnHighlight()
	SetMeta(models.Meta)
	SetMetrics(models.Metrics)
}
