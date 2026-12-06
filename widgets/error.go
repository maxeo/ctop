package widgets

import (
	"fmt"
	"strings"
	"time"

	ui "github.com/gizak/termui"
	"github.com/maxeo/ctop/cwidgets"
)

type ErrorView struct {
	*ui.Par
	lines   []string
	lastKey string
}

func NewErrorView() *ErrorView {
	const yPad = 1
	const xPad = 2

	p := ui.NewPar("")
	p.X = xPad
	p.Y = yPad
	p.Border = true
	p.Height = 10
	p.Width = 20
	p.PaddingTop = yPad
	p.PaddingBottom = yPad
	p.PaddingLeft = xPad
	p.PaddingRight = xPad
	p.BorderLabel = errorTitle
	p.Bg = ui.ThemeAttr("bg")
	p.TextFgColor = ui.ThemeAttr("status.warn")
	p.TextBgColor = ui.ThemeAttr("menu.text.bg")
	p.BorderFg = ui.ThemeAttr("status.warn")
	p.BorderLabelFg = ui.ThemeAttr("status.warn")
	return &ErrorView{Par: p, lines: make([]string, 0, 50)}
}

const (
	errorTitle      = " ctop - error "
	connectingTitle = " ctop - connecting "
)

// SetConnecting switches the title between "connecting" (waiting for the
// engine, nothing wrong yet) and "error".
func (w *ErrorView) SetConnecting(connecting bool) {
	if connecting {
		w.BorderLabel = connectingTitle
		w.BorderFg = ui.ThemeAttr("par.text.fg")
		w.BorderLabelFg = ui.ThemeAttr("par.text.fg")
		w.TextFgColor = ui.ThemeAttr("par.text.fg")
		return
	}
	w.BorderLabel = errorTitle
	w.BorderFg = ui.ThemeAttr("status.warn")
	w.BorderLabelFg = ui.ThemeAttr("status.warn")
	w.TextFgColor = ui.ThemeAttr("status.warn")
}

// Set shows s: if key is the one of the last message, it replaces that
// message (e.g. a connection attempt counting its seconds), otherwise it
// is appended.
func (w *ErrorView) Set(key, s string) {
	if key == w.lastKey && len(w.lines) >= 2 {
		w.lines = w.lines[:len(w.lines)-2]
	}
	w.lastKey = key
	w.Append(s)
}

func (w *ErrorView) Append(s string) {
	if len(w.lines)+2 >= cap(w.lines) {
		w.lines = append(w.lines[:0], w.lines[2:]...)
	}
	ts := time.Now().Local().Format("15:04:05 MST")
	w.lines = append(w.lines, fmt.Sprintf("[%s] %s", ts, s))
	w.lines = append(w.lines, "")
}

func (w *ErrorView) Buffer() ui.Buffer {
	// InnerHeight reads the inner area as of the last Align: on the first
	// render it was still zero, every line was skipped and the view showed
	// an empty box
	w.Align()
	offset := len(w.lines) - w.InnerHeight()
	if offset < 0 {
		offset = 0
	}
	w.Text = strings.Join(w.lines[offset:len(w.lines)], "\n")
	return w.Par.Buffer()
}

// minimum size of the view: termui panics on a negative inner width (the
// border label is trimmed to it), e.g. when the terminal reports 0x0
const (
	minErrWidth  = 20
	minErrHeight = 5
)

func (w *ErrorView) Resize() {
	h := cwidgets.TermHeight() - (w.PaddingTop + w.PaddingBottom)
	wd := cwidgets.TermWidth() - (w.PaddingLeft + w.PaddingRight)
	w.Height = max(h, minErrHeight)
	w.SetWidth(max(wd, minErrWidth))
}
