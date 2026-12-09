package container

import (
	"testing"

	"github.com/maxeo/ctop/connector/collector"
	"github.com/maxeo/ctop/connector/manager"
)

func newTestContainer(name string) *Container {
	c := New(name, collector.NewMock(1), manager.NewMock())
	c.SetMeta("name", name)
	return c
}

func TestSetSize(t *testing.T) {
	c := newTestContainer("a")
	if c.SizeRw() != -1 || c.SizeRootFs() != -1 {
		t.Fatalf("size before the first refresh = %d/%d, want -1/-1", c.SizeRw(), c.SizeRootFs())
	}
	c.SetSize(48<<20, 1200<<20)
	if c.SizeRw() != 48<<20 || c.SizeRootFs() != 1200<<20 {
		t.Errorf("size = %d/%d", c.SizeRw(), c.SizeRootFs())
	}
	if c.GetMeta("size") != "48M" || c.GetMeta("vsize") != "1G" {
		t.Errorf("meta = %q/%q", c.GetMeta("size"), c.GetMeta("vsize"))
	}
	// unknown: no "-1B", the widgets show "-"
	c.SetSize(-1, -5)
	if c.SizeRw() != -1 || c.SizeRootFs() != -1 || c.GetMeta("size") != "" || c.GetMeta("vsize") != "" {
		t.Errorf("unknown size = %d/%d, meta %q/%q", c.SizeRw(), c.SizeRootFs(), c.GetMeta("size"), c.GetMeta("vsize"))
	}
}

// TestMetaConcurrent writes the metadata from several goroutines, as the
// connector does (inspect, status events, disk size); with -race it also
// checks the reads.
func TestMetaConcurrent(t *testing.T) {
	c := newTestContainer("a")
	done := make(chan struct{})
	for i := 0; i < 4; i++ {
		go func(i int) {
			defer func() { done <- struct{}{} }()
			for n := 0; n < 1000; n++ {
				switch i {
				case 0:
					c.SetMeta("state", "running")
				case 1:
					c.SetMeta("health", "healthy")
				case 2:
					c.SetSize(int64(n), int64(2*n))
				default:
					_ = c.GetMeta("state")
					_ = c.MetaCopy()
				}
			}
		}(i)
	}
	for i := 0; i < 4; i++ {
		<-done
	}
}

func TestSortBySize(t *testing.T) {
	small, big, unknown := newTestContainer("small"), newTestContainer("big"), newTestContainer("unknown")
	small.SetSize(1<<20, 900<<20)
	big.SetSize(50<<20, 100<<20)

	size, vsize := Sorters["size"], Sorters["vsize"]
	if !size(big, small) || !size(small, unknown) {
		t.Error("size: want big, small, unknown")
	}
	if !vsize(small, big) || !vsize(big, unknown) {
		t.Error("vsize: want small, big, unknown")
	}
}
