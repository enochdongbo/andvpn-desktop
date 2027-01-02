// Package loginvpn runs OpenVPN, OpenConnect and SoftEther for iPhone and iPad.
// SoftEther is reached through its SSTP mode, which hands out an address by
// itself instead of needing a network card in software.
package loginvpn

import (
	"context"
	"errors"
	"fmt"
	"io"
	"net"
	"sync"
	"time"

	"github.com/xen0bit/veepin/anyconnect"
	"github.com/xen0bit/veepin/client"
	"github.com/xen0bit/veepin/dataplane"
	"github.com/xen0bit/veepin/openvpn"
	"github.com/xen0bit/veepin/sstp"
)

const (
	// connectLimit is how long the first connection may take.
	connectLimit = 18 * time.Second
	// reconnectLimit is how long a lost connection is retried.
	reconnectLimit = 60 * time.Second
)

// renewAfter replaces an OpenVPN session before the server renews its keys,
// which it does every hour and which this client cannot do in place.
var renewAfter = 45 * time.Minute

// Config is a connection type and the profile the site made for it.
type Config struct {
	Protocol string `json:"protocol"` // OPENVPN, OPENCONNECT or SOFTETHER
	Profile  string `json:"profile"`
}

// Info is how to set up the phone's tunnel.
type Info struct {
	Address string   `json:"address"`
	Netmask string   `json:"netmask"`
	DNS     []string `json:"dns"`
	MTU     int      `json:"mtu"`
}

// Status describes a running tunnel.
type Status struct {
	Running  bool   `json:"running"`
	Error    string `json:"error,omitempty"`
	Received uint64 `json:"rxBytes"`
	Sent     uint64 `json:"txBytes"`
}

// Tunnel is one connection, kept up across short losses.
type Tunnel struct {
	Info Info

	dial   func(context.Context) (client.Session, client.Result, error)
	renew  time.Duration
	device *dataplane.Device
	cancel context.CancelFunc
	ended  chan struct{}

	mu  sync.Mutex
	err error
}

// Start signs in and returns once the server has given an address.
func Start(cfg Config) (*Tunnel, error) {
	dial, err := dialer(cfg)
	if err != nil {
		return nil, err
	}
	t := &Tunnel{dial: dial, device: dataplane.NewDevice(), ended: make(chan struct{})}
	if cfg.Protocol == "OPENVPN" {
		t.renew = renewAfter
	}
	ctx, cancel := context.WithCancel(context.Background())
	t.cancel = cancel
	first, stop := context.WithTimeout(ctx, connectLimit)
	defer stop()
	session, result, err := dial(first)
	if err != nil {
		cancel()
		t.device.Close()
		return nil, plain(err)
	}
	t.Info = info(result)
	go t.keep(ctx, client.Monitor(session))
	return t, nil
}

// Attach connects the phone's tunnel. Packets flow from now on.
func (t *Tunnel) Attach(rw io.ReadWriteCloser) { t.device.Attach(rw) }

// Stop ends the tunnel.
func (t *Tunnel) Stop() {
	t.cancel()
	t.device.Close()
	select {
	case <-t.ended:
	case <-time.After(3 * time.Second):
	}
}

// Status reports whether it is still up, and the bytes moved.
func (t *Tunnel) Status() Status {
	s := Status{
		Running:  true,
		Received: t.device.Received.Load(),
		Sent:     t.device.Sent.Load(),
	}
	select {
	case <-t.ended:
		s.Running = false
		t.mu.Lock()
		if t.err != nil {
			s.Error = t.err.Error()
		}
		t.mu.Unlock()
	default:
	}
	return s
}

// keep waits on the session and replaces it when it is lost or due.
func (t *Tunnel) keep(ctx context.Context, session client.Session) {
	defer close(t.ended)
	for {
		wait, stop := ctx, context.CancelFunc(func() {})
		if t.renew > 0 {
			wait, stop = context.WithTimeout(ctx, t.renew)
		}
		_ = session.Wait(wait)
		stop()
		next, err := t.redial(ctx)
		session.Close()
		if err != nil {
			t.mu.Lock()
			t.err = err
			t.mu.Unlock()
			return
		}
		session = next
	}
}

func (t *Tunnel) redial(ctx context.Context) (client.Session, error) {
	limit := time.Now().Add(reconnectLimit)
	for pause := time.Second; ; pause = min(pause*2, 10*time.Second) {
		if ctx.Err() != nil {
			return nil, ctx.Err()
		}
		attempt, stop := context.WithTimeout(ctx, connectLimit)
		session, result, err := t.dial(attempt)
		stop()
		if err == nil {
			if result.AssignedIP.String() == t.Info.Address {
				return client.Monitor(session), nil
			}
			// The phone's tunnel was set up for the old address.
			session.Close()
			return nil, errors.New("the server gave this device a new address, please connect again")
		}
		if errors.Is(err, client.ErrAuth) || time.Now().After(limit) {
			return nil, plain(err)
		}
		select {
		case <-ctx.Done():
		case <-time.After(pause):
		}
	}
}

func dialer(cfg Config) (func(context.Context) (client.Session, client.Result, error), error) {
	switch cfg.Protocol {
	case "OPENVPN":
		profile, err := openvpn.ParseConfig(cfg.Profile)
		if err != nil {
			return nil, fmt.Errorf("this OpenVPN profile cannot be used: %w", err)
		}
		return func(ctx context.Context) (client.Session, client.Result, error) {
			return openvpn.Dial(ctx, *profile)
		}, nil
	case "OPENCONNECT":
		l, err := openConnectLogin(cfg.Profile)
		if err != nil {
			return nil, err
		}
		return func(ctx context.Context) (client.Session, client.Result, error) {
			return anyconnect.Dial(ctx, anyconnect.Config{
				Server: l.server, Port: l.port, Username: l.username, Password: l.password,
				RootCAs: testRoots,
			})
		}, nil
	case "SOFTETHER":
		l, err := softEtherLogin(cfg.Profile)
		if err != nil {
			return nil, err
		}
		return func(ctx context.Context) (client.Session, client.Result, error) {
			return sstp.Dial(ctx, sstp.Config{
				Server: l.server, Port: l.port,
				Username: l.username + "@" + l.hub, Password: l.password,
				RootCAs: testRoots,
			})
		}, nil
	}
	return nil, fmt.Errorf("%s engine is not installed", cfg.Protocol)
}

func info(r client.Result) Info {
	i := Info{Address: r.AssignedIP.String(), Netmask: net.IP(r.Netmask).String(), MTU: r.MTU}
	for _, server := range r.DNS {
		i.DNS = append(i.DNS, server.String())
	}
	// Leave room for the encryption around each packet, so that nothing has to
	// be cut in two on the way.
	if i.MTU < 1280 || i.MTU > 1400 {
		i.MTU = 1400
	}
	return i
}

// plain turns a failure into words for the person holding the phone.
func plain(err error) error {
	switch {
	case errors.Is(err, client.ErrAuth):
		return errors.New("the server refused the login: authentication failed")
	case errors.Is(err, context.DeadlineExceeded):
		return errors.New("timed out waiting for the server")
	case errors.Is(err, context.Canceled):
		return errors.New("connection cancelled")
	}
	return err
}
