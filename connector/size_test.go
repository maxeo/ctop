package connector

import (
	"testing"
	"time"
)

func TestSizeScheduler(t *testing.T) {
	t0 := time.Date(2026, 1, 1, 0, 0, 0, 0, time.UTC)
	at := func(d time.Duration) time.Time { return t0.Add(d) }

	steps := []struct {
		name    string
		now     time.Time
		listed  bool
		watched string
		want    sizeAction
	}{
		{"nothing shown", at(0), false, "", sizeNothing},
		{"single view opened", at(1 * time.Second), false, "a", sizeOne},
		{"same container, too soon", at(30 * time.Second), false, "a", sizeNothing},
		{"another container", at(31 * time.Second), false, "b", sizeOne},
		{"interval elapsed", at(91 * time.Second), false, "b", sizeOne},
		{"column enabled", at(92 * time.Second), true, "b", sizeAll},
		{"column, too soon", at(100 * time.Second), true, "", sizeNothing},
		{"column, interval elapsed", at(152 * time.Second), true, "", sizeAll},
		{"column disabled", at(153 * time.Second), false, "", sizeNothing},
		{"column enabled again: at once", at(160 * time.Second), true, "", sizeAll},
		{"view closed and reopened", at(170 * time.Second), false, "b", sizeOne},
	}
	var s sizeScheduler
	for _, st := range steps {
		if got := s.next(st.now, st.listed, st.watched); got != st.want {
			t.Errorf("%s: got %d, want %d", st.name, got, st.want)
		}
	}
}
