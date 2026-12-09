package compact

import (
	"github.com/maxeo/ctop/models"
)

// SizeCol shows a disk size of the container (see container/size.go): "-"
// until the connector has computed it, which takes a few seconds after the
// column is enabled.
type SizeCol struct {
	*TextCol
	metaName string
}

// NewSizeCol shows the size of the writable layer.
func NewSizeCol() CompactCol {
	c := &SizeCol{NewTextCol("SIZE"), "size"}
	c.fWidth = 6
	return c
}

// NewVSizeCol shows the size of the image and the writable layer.
func NewVSizeCol() CompactCol {
	c := &SizeCol{NewTextCol("VSIZE"), "vsize"}
	c.fWidth = 6
	return c
}

func (w *SizeCol) SetMeta(m models.Meta) {
	v := m.Get(w.metaName)
	if v == "" {
		v = "-"
	}
	w.setText(v)
}

// Reset keeps the value, as MetaCol does: a stopped container keeps its
// writable layer.
func (w *SizeCol) Reset() {}
