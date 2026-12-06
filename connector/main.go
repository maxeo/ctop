package connector

import (
	"fmt"
	"sort"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"github.com/maxeo/ctop/container"
	"github.com/maxeo/ctop/logging"
)

var (
	log     = logging.Init()
	enabled = make(map[string]ConnectorFn)
)

type ConnectorFn func() (Connector, error)

type Connector interface {
	// All returns a pre-sorted container.Containers of all discovered containers
	All() container.Containers
	// Get returns a single container.Container by ID
	Get(string) (*container.Container, bool)
	// Wait blocks until the underlying connection is lost
	Wait() struct{}
}

// ConnectorSuper provides initial connection and retry on failure for
// an undlerying Connector type
type ConnectorSuper struct {
	conn   Connector
	connFn ConnectorFn
	err    error
	lock   sync.RWMutex
}

// connectingTo is the endpoint of the connection attempt in progress, set
// by the connector as soon as it knows it.
var connectingTo atomic.Value // string

func setConnecting(endpoint string) { connectingTo.Store(endpoint) }

// ConnectingError is the state of a connection attempt in progress. Its
// message tells the endpoint and how long the attempt has been waiting.
type ConnectingError struct {
	Start     time.Time
	Reconnect bool
}

func (e *ConnectingError) Error() string {
	verb := "connecting"
	if e.Reconnect {
		verb = "connection lost, reconnecting"
	}
	msg := verb
	endpoint, _ := connectingTo.Load().(string)
	if endpoint != "" {
		msg += " to " + endpoint
	}
	if s := int(time.Since(e.Start).Seconds()); s >= 2 {
		msg += fmt.Sprintf(" (%ds)", s)
		if strings.Contains(endpoint, "podman") {
			msg += " - waiting for the Podman API service to start (socket activation); on slow devices this takes up to a minute"
		}
	}
	return msg
}

// OnConnected, if set, is called (in its own goroutine) each time a
// connection is established, so the UI can show the containers at once
// instead of on its next tick.
var OnConnected func()

func NewConnectorSuper(connFn ConnectorFn) *ConnectorSuper {
	cs := &ConnectorSuper{
		connFn: connFn,
		err:    &ConnectingError{Start: time.Now()},
	}
	go cs.loop()
	return cs
}

// Get returns the underlying Connector, or nil and an error
// if the Connector is not yet initialized or is disconnected.
func (cs *ConnectorSuper) Get() (Connector, error) {
	cs.lock.RLock()
	defer cs.lock.RUnlock()
	if cs.err != nil {
		return nil, cs.err
	}
	return cs.conn, nil
}

func (cs *ConnectorSuper) setError(err error) {
	cs.lock.Lock()
	defer cs.lock.Unlock()
	cs.err = err
}

func (cs *ConnectorSuper) loop() {
	const interval = 3
	reconnect := false
	for {
		log.Infof("initializing connector")
		cs.setError(&ConnectingError{Start: time.Now(), Reconnect: reconnect})

		conn, err := cs.connFn()
		if err != nil {
			cs.setError(fmt.Errorf("%w (retrying in %ds)", err, interval))
			log.Errorf("failed to initialize connector: %s (%T)", err, err)
			log.Errorf("retrying in %ds", interval)
			time.Sleep(interval * time.Second)
		} else {
			cs.conn = conn
			cs.setError(nil)
			log.Infof("successfully initialized connector")
			if OnConnected != nil {
				go OnConnected()
			}

			// wait until connection closed
			cs.conn.Wait()
			reconnect = true
			log.Infof("connector closed")
		}
	}
}

// Enabled returns names for all enabled connectors on the current platform
func Enabled() (a []string) {
	for k := range enabled {
		a = append(a, k)
	}
	sort.Strings(a)
	return a
}

// ByName returns a ConnectorSuper for a given name, or error if the connector
// does not exists on the current platform
func ByName(s string) (*ConnectorSuper, error) {
	if cfn, ok := enabled[s]; ok {
		return NewConnectorSuper(cfn), nil
	}
	return nil, fmt.Errorf("invalid connector type \"%s\"", s)
}
