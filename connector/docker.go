package connector

import (
	"fmt"
	"net"
	"sort"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"github.com/hako/durafmt"

	api "github.com/fsouza/go-dockerclient"
	"github.com/maxeo/ctop/connector/collector"
	"github.com/maxeo/ctop/connector/manager"
	"github.com/maxeo/ctop/container"
)

func init() {
	enabled["docker"] = NewDocker
	enabled["podman"] = NewPodman
}

// container events that change the state; "died" and "restart" come from
// Podman, which otherwise speaks the Docker names on its compatible API
var actionToStatus = map[string]string{
	"start":   "running",
	"restart": "running",
	"die":     "exited",
	"died":    "exited",
	"stop":    "exited",
	"pause":   "paused",
	"unpause": "running",
}

type StatusUpdate struct {
	Cid    string
	Field  string // "status" or "health"
	Status string
}

type Docker struct {
	client       *api.Client
	containers   map[string]*container.Container
	needsRefresh chan string // container IDs requiring refresh
	statuses     chan StatusUpdate
	closed       chan struct{}
	lock         sync.RWMutex
	sizeWatch    atomic.Value  // string: container of the open single view (see docker_size.go)
	sizeNow      chan struct{} // wakes the size loop when sizeWatch changes
}

// NewDocker connects to Docker, or to the Docker-compatible API of Podman
// when no Docker socket is found (see resolveEndpoint).
func NewDocker() (Connector, error) { return newDockerAPI("docker") }

// NewPodman connects to the Docker-compatible API of Podman
// (podman.socket), rootless or rootful.
func NewPodman() (Connector, error) { return newDockerAPI("podman") }

func newClient(kind string) (*api.Client, error) {
	endpoint, err := resolveEndpoint(kind, systemEndpointEnv())
	if err != nil {
		return nil, err
	}
	var client *api.Client
	if endpoint == "" {
		client, err = api.NewClientFromEnv()
	} else {
		client, err = api.NewClient(endpoint)
	}
	if err != nil {
		return nil, err
	}
	log.Infof("%s-connector endpoint: %s", kind, client.Endpoint())
	setConnecting(client.Endpoint())
	return client, nil
}

func newDockerAPI(kind string) (Connector, error) {
	client, err := newClient(kind)
	if err != nil {
		return nil, err
	}
	cm := &Docker{
		client:       client,
		containers:   make(map[string]*container.Container),
		needsRefresh: make(chan string, 60),
		statuses:     make(chan StatusUpdate, 60),
		closed:       make(chan struct{}),
		lock:         sync.RWMutex{},
		sizeNow:      make(chan struct{}, 1),
	}
	cm.sizeWatch.Store("") // no single view open

	// pre-flight healthcheck: /_ping, not /info. Podman answers /info (and
	// /version) by running "podman info", which execs the OCI runtime and
	// conmon to read their versions: tens of seconds on a Raspberry Pi Zero,
	// on top of the start of the API service by socket activation.
	start := time.Now()
	if err := client.Ping(); err != nil {
		return nil, err
	}
	log.Infof("%s-connector: engine answered in %s", kind, time.Since(start).Round(time.Millisecond))

	go cm.Loop()
	go cm.LoopStatuses()
	cm.refreshAll()
	go cm.watchEvents()
	go cm.sizeLoop()
	return cm, nil
}

// Docker implements Connector
func (cm *Docker) Wait() struct{} { return <-cm.closed }

// Docker events watcher
func (cm *Docker) watchEvents() {
	log.Info("docker event listener starting")
	events := make(chan *api.APIEvents)
	// events are filtered here rather than by the daemon: Podman names some
	// of them differently ("remove" for "destroy", health_status without the
	// status in the action)
	opts := api.EventsOptions{Filters: map[string][]string{
		"type": {"container"},
	}}
	if err := cm.client.AddEventListenerWithOptions(opts, events); err != nil {
		log.Errorf("failed to add event listener: %v", err)
		return
	}

	for e := range events {
		ev := classifyEvent(e)
		if ev.op == eventIgnore {
			continue
		}
		if log.IsDebugEnabled() {
			log.Debugf("handling container event: action=%s id=%s %s", e.Action, e.ID, ev.value)
		}
		switch ev.op {
		case eventHealth:
			cm.statuses <- StatusUpdate{e.ID, "health", ev.value}
		case eventStatus:
			cm.statuses <- StatusUpdate{e.ID, "status", ev.value}
		case eventRefresh:
			cm.needsRefresh <- e.ID
		case eventDelete:
			cm.delByID(e.ID)
		}
	}
	log.Info("docker event listener exited")
	close(cm.closed)
}

type eventOp int

const (
	eventIgnore  eventOp = iota
	eventHealth          // value: new health status
	eventStatus          // value: new state
	eventRefresh         // inspect the container again
	eventDelete          // the container is gone
)

type containerEvent struct {
	op    eventOp
	value string
}

// classifyEvent maps a container event of Docker or of the Docker-compatible
// API of Podman to what ctop does with it.
func classifyEvent(e *api.APIEvents) containerEvent {
	if e.Type != "" && e.Type != "container" {
		return containerEvent{}
	}
	action := e.Action
	if action == "" {
		action = e.Status
	}
	switch {
	// Docker: "health_status: healthy", the most frequent event
	case strings.HasPrefix(action, "health_status: "):
		return containerEvent{eventHealth, strings.TrimPrefix(action, "health_status: ")}
	// Podman: "health_status", the status is an attribute
	case action == "health_status":
		if h := e.Actor.Attributes["health_status"]; h != "" {
			return containerEvent{eventHealth, h}
		}
		return containerEvent{}
	// "rename" matters for `docker compose up`: it creates the new container
	// under a temporary "<old id>_<name>" name and renames it afterwards
	case action == "create", action == "rename":
		return containerEvent{op: eventRefresh}
	// "remove" is the Podman name of "destroy"
	case action == "destroy", action == "remove":
		return containerEvent{op: eventDelete}
	}
	// check if this action changes status e.g. start -> running
	if status := actionToStatus[action]; status != "" {
		return containerEvent{eventStatus, status}
	}
	return containerEvent{}
}

func portsFormat(ports map[api.Port][]api.PortBinding) string {
	var exposed []string
	var published []string

	for k, v := range ports {
		if len(v) == 0 {
			exposed = append(exposed, string(k))
			continue
		}
		for _, binding := range v {
			s := fmt.Sprintf("%s:%s -> %s", binding.HostIP, binding.HostPort, k)
			published = append(published, s)
		}
	}

	return strings.Join(append(exposed, published...), "\n")
}

// webPort returns host:port of the lowest published TCP port, preferring
// IPv4 bindings; bindings on every address use "localhost".
func webPort(ports map[api.Port][]api.PortBinding) string {
	best, bestPort := "", 0
	for p, bindings := range ports {
		if p.Proto() != "tcp" {
			continue
		}
		for _, b := range bindings {
			n, err := strconv.Atoi(b.HostPort)
			if err != nil || n <= 0 {
				continue
			}
			v6 := strings.Contains(b.HostIP, ":")
			if best != "" && (n > bestPort || (n == bestPort && v6)) {
				continue
			}
			host := b.HostIP
			if host == "" || host == "0.0.0.0" || host == "::" {
				host = "localhost"
			}
			best, bestPort = net.JoinHostPort(host, b.HostPort), n
		}
	}
	return best
}

func ipsFormat(networks map[string]api.ContainerNetwork) string {
	var ips []string

	for k, v := range networks {
		if v.IPAddress == "" {
			// e.g. the host network: no address of its own
			ips = append(ips, k)
			continue
		}
		ips = append(ips, fmt.Sprintf("%s:%s", k, v.IPAddress))
	}
	sort.Strings(ips)

	return strings.Join(ips, "\n")
}

func (cm *Docker) refresh(c *container.Container) {
	insp, found, failed := cm.inspect(c.Id)
	if failed {
		return
	}
	// remove container if no longer exists
	if !found {
		cm.delByID(c.Id)
		return
	}
	c.SetMeta("name", shortName(insp.Name))
	c.SetMeta("image", insp.Config.Image)
	c.SetMeta("IPs", ipsFormat(insp.NetworkSettings.Networks))
	c.SetMeta("ports", portsFormat(insp.NetworkSettings.Ports))
	webPort := webPort(insp.NetworkSettings.Ports)
	if webPort != "" {
		c.SetMeta("Web Port", webPort)
	}
	c.SetMeta("created", insp.Created.Format("Mon Jan 02 15:04:05 2006"))
	c.SetMeta("uptime", calcUptime(insp))
	c.SetMeta("health", insp.State.Health.Status)
	c.SetMeta("restarts", fmt.Sprintf("%d", insp.RestartCount))
	c.SetMeta("[ENV-VAR]", strings.Join(insp.Config.Env, ";"))
	c.SetDetails(dockerDetails(insp))
	c.SetState(insp.State.Status)
}

func (cm *Docker) inspect(id string) (insp *api.Container, found bool, failed bool) {
	c, err := cm.client.InspectContainerWithOptions(api.InspectContainerOptions{ID: id})
	if err != nil {
		if _, notFound := err.(*api.NoSuchContainer); notFound {
			return c, false, false
		}
		// other error e.g. connection failed
		log.Errorf("%s (%T)", err.Error(), err)
		return c, false, true
	}
	return c, true, false
}

func calcUptime(insp *api.Container) string {
	endTime := insp.State.FinishedAt
	if endTime.IsZero() || insp.State.Running {
		endTime = time.Now()
	}
	uptime := endTime.Sub(insp.State.StartedAt)
	return durafmt.Parse(uptime).LimitFirstN(1).String()
}

// Mark all container IDs for refresh
func (cm *Docker) refreshAll() {
	opts := api.ListContainersOptions{All: true}
	allContainers, err := cm.client.ListContainers(opts)
	if err != nil {
		log.Errorf("%s (%T)", err.Error(), err)
		return
	}

	for _, i := range allContainers {
		c := cm.MustGet(i.ID)
		c.SetMeta("name", shortName(i.Names[0]))
		c.SetState(i.State)
		cm.needsRefresh <- c.Id
	}
}

func (cm *Docker) Loop() {
	for {
		select {
		case id := <-cm.needsRefresh:
			c := cm.MustGet(id)
			cm.refresh(c)
		case <-cm.closed:
			return
		}
	}
}

func (cm *Docker) LoopStatuses() {
	for {
		select {
		case statusUpdate := <-cm.statuses:
			c, _ := cm.Get(statusUpdate.Cid)
			if c != nil {
				if statusUpdate.Field == "health" {
					c.SetMeta("health", statusUpdate.Status)
				} else {
					c.SetState(statusUpdate.Status)
				}
			}
		case <-cm.closed:
			return
		}
	}
}

// MustGet gets a single container, creating one anew if not existing
func (cm *Docker) MustGet(id string) *container.Container {
	c, ok := cm.Get(id)
	// append container struct for new containers
	if !ok {
		// create collector
		collector := collector.NewDocker(cm.client, id)
		// create manager
		manager := manager.NewDocker(cm.client, id)
		// create container
		c = container.New(id, collector, manager)
		cm.lock.Lock()
		cm.containers[id] = c
		cm.lock.Unlock()
	}
	return c
}

// Docker implements Connector
func (cm *Docker) Get(id string) (*container.Container, bool) {
	cm.lock.RLock()
	c, ok := cm.containers[id]
	cm.lock.RUnlock()
	return c, ok
}

// Remove containers by ID
func (cm *Docker) delByID(id string) {
	cm.lock.Lock()
	delete(cm.containers, id)
	cm.lock.Unlock()
	log.Infof("removed dead container: %s", id)
}

// Docker implements Connector
func (cm *Docker) All() (containers container.Containers) {
	cm.lock.RLock()
	for _, c := range cm.containers {
		containers = append(containers, c)
	}
	cm.lock.RUnlock()

	containers.Sort()
	containers.Filter()
	return containers
}

// use primary container name
func shortName(name string) string {
	return strings.TrimPrefix(name, "/")
}
