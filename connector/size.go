package connector

import (
	"slices"
	"time"

	"github.com/maxeo/ctop/config"
)

// The disk size of a container (see container/size.go) is not a metric of
// the stats stream: the engine computes it by walking the files of the
// writable layer, which is slow with many files or on small devices. So it
// is refreshed every sizeInterval, and only while it is shown:
//   - the "size" or "vsize" column is enabled, or the list is sorted by
//     them: the size of every container, with one list call;
//   - otherwise the single view of a container is open (see SizeWatcher):
//     the size of that container only.
const (
	sizeInterval = 60 * time.Second
	// how often the loop checks whether the size is shown, so that it
	// appears a few seconds after the column is enabled
	sizeCheck = 5 * time.Second
)

// SizeWatcher is a connector that computes the disk size of the container
// whose single view is open.
type SizeWatcher interface {
	// WatchSize computes the size of container id at once, then every
	// sizeInterval, until called with another id ("": none).
	WatchSize(id string)
}

// sizeColumns are the columns and sort fields that show the disk size.
var sizeColumns = []string{"size", "vsize"}

// sizeListed tells whether the list shows the disk size: one of its
// columns is enabled, or the list is sorted by it.
func sizeListed() bool {
	if slices.Contains(sizeColumns, config.GetVal("sortField")) {
		return true
	}
	for _, name := range config.EnabledColumns() {
		if slices.Contains(sizeColumns, name) {
			return true
		}
	}
	return false
}

// sizeScheduler decides when to compute the sizes; it is not safe for
// concurrent use (the size loop of the connector owns it).
type sizeScheduler struct {
	lastAll time.Time // last refresh of every container, zero if none
	lastOne time.Time // last refresh of the watched container
	lastID  string    // container of lastOne
}

// sizeAction is what the size loop does on a check.
type sizeAction int

const (
	sizeNothing sizeAction = iota
	sizeAll                // the sizes of every container
	sizeOne                // the size of the watched container
)

// next returns what to do at time now, given whether the list shows the
// size and the watched container ("": none), and records it as done.
func (s *sizeScheduler) next(now time.Time, listed bool, watched string) sizeAction {
	if listed {
		// the list call covers the watched container too
		if s.lastAll.IsZero() || now.Sub(s.lastAll) >= sizeInterval {
			s.lastAll = now
			return sizeAll
		}
		return sizeNothing
	}
	// at once when a column is enabled again
	s.lastAll = time.Time{}
	if watched == "" {
		s.lastID = ""
		return sizeNothing
	}
	if watched != s.lastID || now.Sub(s.lastOne) >= sizeInterval {
		s.lastOne, s.lastID = now, watched
		return sizeOne
	}
	return sizeNothing
}
