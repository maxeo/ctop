package connector

import (
	"time"

	api "github.com/fsouza/go-dockerclient"
)

// Docker implements SizeWatcher
func (cm *Docker) WatchSize(id string) {
	cm.sizeWatch.Store(id)
	if id == "" {
		return
	}
	select {
	case cm.sizeNow <- struct{}{}:
	default: // a check is already pending
	}
}

// sizeLoop refreshes the disk size of the containers while it is shown
// (see size.go). It runs the engine calls one at a time, so a slow engine
// is never asked again before it has answered.
func (cm *Docker) sizeLoop() {
	ticker := time.NewTicker(sizeCheck)
	defer ticker.Stop()
	var s sizeScheduler
	for {
		select {
		case <-cm.closed:
			return
		case <-ticker.C:
		case <-cm.sizeNow:
		}
		watched, _ := cm.sizeWatch.Load().(string)
		switch s.next(time.Now(), sizeListed(), watched) {
		case sizeAll:
			cm.refreshSizes()
		case sizeOne:
			cm.refreshSize(watched)
		}
	}
}

// refreshSizes sets the size of every container, with one list call.
func (cm *Docker) refreshSizes() {
	start := time.Now()
	list, err := cm.client.ListContainers(api.ListContainersOptions{All: true, Size: true})
	if err != nil {
		log.Errorf("container sizes: %s (%T)", err.Error(), err)
		return
	}
	for _, i := range list {
		if c, ok := cm.Get(i.ID); ok {
			c.SetSize(i.SizeRw, i.SizeRootFs)
		}
	}
	log.Infof("container sizes: %d containers in %s", len(list), time.Since(start).Round(time.Millisecond))
}

// refreshSize sets the size of container id.
func (cm *Docker) refreshSize(id string) {
	c, ok := cm.Get(id)
	if !ok {
		return
	}
	start := time.Now()
	insp, err := cm.client.InspectContainerWithOptions(api.InspectContainerOptions{ID: id, Size: true})
	if err != nil {
		log.Errorf("container size of %s: %s (%T)", id, err.Error(), err)
		return
	}
	c.SetSize(insp.SizeRw, insp.SizeRootFs)
	log.Infof("container size of %s in %s", id, time.Since(start).Round(time.Millisecond))
}
