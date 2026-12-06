package compact

import (
	"fmt"
	"strconv"

	"github.com/maxeo/ctop/cwidgets"
	"github.com/maxeo/ctop/models"

	ui "github.com/gizak/termui"
)

// Column that shows container's meta property i.e. name, id, image tc.
type MetaCol struct {
	*TextCol
	metaName string
}

func (w *MetaCol) SetMeta(m models.Meta) {
	w.setText(m.Get(w.metaName))
}

// Reset keeps the value: Reset runs when the metrics stream of a container
// ends, i.e. when it stops, and the metadata of a stopped container (name,
// id...) is still valid. Clearing it raced with the SetMeta of the new state
// and could leave a stopped container without a name.
func (w *MetaCol) Reset() {}

func NewNameCol() CompactCol {
	c := &MetaCol{NewTextCol("NAME"), "name"}
	c.fWidth = 30
	return c
}

func NewCIDCol() CompactCol {
	c := &MetaCol{NewTextCol("CID"), "id"}
	c.fWidth = 12
	return c
}

func NewImageCol() CompactCol {
	return &MetaCol{NewTextCol("IMAGE"), "image"}
}

func NewPortsCol() CompactCol {
	return &MetaCol{NewTextCol("PORTS"), "ports"}
}

func NewIpsCol() CompactCol {
	return &MetaCol{NewTextCol("IPs"), "IPs"}
}

func NewCreatedCol() CompactCol {
	c := &MetaCol{NewTextCol("CREATED"), "created"}
	c.fWidth = 19 // Year will be stripped e.g. "Thu Nov 26 07:44:03" without 2020 at end
	return c
}

type NetCol struct {
	*TextCol
}

func NewNetCol() CompactCol {
	return &NetCol{NewTextCol("NET RX/TX")}
}

func (w *NetCol) SetMetrics(m models.Metrics) {
	label := fmt.Sprintf("%s / %s", cwidgets.ByteFormat64Short(m.NetRx), cwidgets.ByteFormat64Short(m.NetTx))
	w.setText(label)
}

type IOCol struct {
	*TextCol
}

func NewIOCol() CompactCol {
	return &IOCol{NewTextCol("IO R/W")}
}

func (w *IOCol) SetMetrics(m models.Metrics) {
	label := fmt.Sprintf("%s / %s", cwidgets.ByteFormat64Short(m.IOBytesRead), cwidgets.ByteFormat64Short(m.IOBytesWrite))
	w.setText(label)
}

type PIDCol struct {
	*TextCol
}

func NewPIDCol() CompactCol {
	w := &PIDCol{NewTextCol("PIDS")}
	w.fWidth = 4
	return w
}

func (w *PIDCol) SetMetrics(m models.Metrics) {
	w.setText(fmt.Sprintf("%d", m.Pids))
}

type UptimeCol struct {
	*TextCol
}

func NewUptimeCol() CompactCol {
	return &UptimeCol{NewTextCol("UPTIME")}
}

// Reset keeps the value, as MetaCol does
func (w *UptimeCol) Reset() {}

func (w *UptimeCol) SetMeta(m models.Meta) {
	w.Text = m.Get("uptime")
}

type HealthCol struct {
	*TextCol
}

func NewHealthCol() CompactCol {
	c := &HealthCol{NewTextCol("HEALTH")}
	c.fWidth = 10
	return c
}

// Reset keeps the value, as MetaCol does
func (w *HealthCol) Reset() {}

func (w *HealthCol) SetMeta(m models.Meta) {
	val := m.Get("health")
	switch val {
	case "healthy":
		w.TextFgColor = ui.ThemeAttr("status.ok")
		w.setText("healthy")
	case "unhealthy":
		w.TextFgColor = ui.ThemeAttr("status.danger")
		w.setText("unhealthy")
	case "starting":
		w.TextFgColor = ui.ThemeAttr("status.warn")
		w.setText("starting")
	default:
		w.TextFgColor = ui.ThemeAttr("par.text.fg")
		w.setText("-")
	}
}

type RestartsCol struct {
	*TextCol
}

func NewRestartsCol() CompactCol {
	c := &RestartsCol{NewTextCol("RESTARTS")}
	c.fWidth = 8
	return c
}

// Reset keeps the value, as MetaCol does
func (w *RestartsCol) Reset() {}

func (w *RestartsCol) SetMeta(m models.Meta) {
	val := m.Get("restarts")
	if val == "" {
		w.TextFgColor = ui.ThemeAttr("par.text.fg")
		w.setText("-")
		return
	}
	w.setText(val)
	n, _ := strconv.Atoi(val)
	switch {
	case n > 5:
		w.TextFgColor = ui.ThemeAttr("status.danger")
	case n > 0:
		w.TextFgColor = ui.ThemeAttr("status.warn")
	default:
		w.TextFgColor = ui.ThemeAttr("par.text.fg")
	}
}

type TextCol struct {
	*ui.Par
	header string
	fWidth int
}

func NewTextCol(header string) *TextCol {
	p := ui.NewPar("-")
	p.Border = false
	p.Height = 1
	p.Width = 20

	return &TextCol{
		Par:    p,
		header: header,
		fWidth: 0,
	}
}

func (w *TextCol) Highlight() {
	w.Bg = ui.ThemeAttr("par.text.fg")
	w.TextFgColor = ui.ThemeAttr("par.text.hi")
	w.TextBgColor = ui.ThemeAttr("par.text.fg")
}

func (w *TextCol) UnHighlight() {
	w.Bg = ui.ThemeAttr("par.text.bg")
	w.TextFgColor = ui.ThemeAttr("par.text.fg")
	w.TextBgColor = ui.ThemeAttr("par.text.bg")
}

// TextCol implements CompactCol
func (w *TextCol) Reset()                    { w.setText("-") }
func (w *TextCol) SetMeta(models.Meta)       {}
func (w *TextCol) SetMetrics(models.Metrics) {}
func (w *TextCol) Header() string            { return w.header }
func (w *TextCol) FixedWidth() int           { return w.fWidth }

func (w *TextCol) setText(s string) {
	if w.fWidth > 0 && len(s) > w.fWidth {
		s = s[0:w.fWidth]
	}
	w.Text = s
}
