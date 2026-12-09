package container

import (
	"github.com/maxeo/ctop/cwidgets"
)

// Disk size of a container, as the engine computes it (docker ps --size):
//   - size: the writable layer, what the container has written on top of
//     its image. The layers of the image are shared by the containers that
//     use it, so this is the space the container actually adds.
//   - vsize: the image and the writable layer together (virtual size).
//
// Computing it walks the files of the writable layer, so the connector
// asks for it only when it is shown, and not on every tick (see
// connector/size.go). -1 until known.

// SetSize stores the disk size of the container and shows it in the "size"
// and "vsize" meta.
// A negative size means unknown: it is shown as "-".
func (c *Container) SetSize(rw, rootFs int64) {
	if rw < 0 {
		rw = -1
	}
	if rootFs < 0 {
		rootFs = -1
	}
	c.sizeRw.Store(rw)
	c.sizeRootFs.Store(rootFs)
	c.setMetas("size", formatSize(rw), "vsize", formatSize(rootFs))
}

// formatSize returns the size as shown, "" (shown as "-") if unknown.
func formatSize(n int64) string {
	if n < 0 {
		return ""
	}
	return cwidgets.ByteFormat64Short(n)
}

// SizeRw returns the size of the writable layer, -1 if not known.
func (c *Container) SizeRw() int64 { return c.sizeRw.Load() }

// SizeRootFs returns the size of the image and the writable layer, -1 if
// not known.
func (c *Container) SizeRootFs() int64 { return c.sizeRootFs.Load() }
