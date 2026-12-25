package main

import (
	"context"
	"errors"
	"fmt"
	"runtime"
	"strconv"
	"time"

	"github.com/xen0bit/veepin/client"
	"github.com/xen0bit/veepin/dataplane"
	_ "github.com/xen0bit/veepin/sstp" // SoftEther is reached through its SSTP mode
)

const (
	// connectLimit is how long one sign-in may take.
	connectLimit = 18 * time.Second
	// reconnectLimit is how long a lost connection is retried.
	reconnectLimit = 60 * time.Second
)

// tunnel is one signed-in session with this computer's routes pointed at it.
type tunnel struct {
	name    string
	session client.Session
	router  *dataplane.ClientRouter
	unblock func() error // takes away our own IPv6 block
}

// connect signs in and sends all traffic through the server. The server's
// certificate is checked against this computer's trusted authorities.
func connect(ctx context.Context, p profile) (*tunnel, error) {
	ctx, cancel := context.WithTimeout(ctx, connectLimit)
	defer cancel()
	options := map[string]string{
		"server": p.Server, "port": strconv.Itoa(p.Port),
		"user": p.Username + "@" + p.Hub, "password": p.Password,
	}
	if runtime.GOOS == "linux" {
		options["tun"] = "andvpnse%d"
	}
	session, result, err := client.Dial(ctx, "sstp", options)
	if err != nil {
		return nil, plain(err)
	}
	router := dataplane.NewClientRouter(dataplane.ClientNetConfig{
		TUNName:    result.TUNName,
		AssignedIP: result.AssignedIP,
		Netmask:    result.Netmask,
		ServerIP:   result.Gateway,
		DNS:        result.DNS,
		FullTunnel: true,

		AllowUnroutedFamily: !routerBlocksIPv6,
	})
	t := &tunnel{name: result.TUNName, session: session, router: router}
	if err := router.Apply(); err != nil {
		t.close()
		return nil, fmt.Errorf("could not send traffic through the tunnel: %w", err)
	}
	if t.unblock, err = blockIPv6(); err != nil {
		t.close()
		return nil, fmt.Errorf("could not block IPv6 outside the tunnel: %w", err)
	}
	return t, nil
}

// close puts routes and DNS back, then signs out.
func (t *tunnel) close() {
	if t.unblock != nil {
		if err := t.unblock(); err != nil {
			fmt.Println("WARNING", err)
		}
	}
	if err := t.router.Revert(); err != nil {
		fmt.Println("WARNING", err)
	}
	t.session.Close()
}

// reconnect retries a lost connection for a while. A refused login is not
// retried: the server counts failed logins.
func reconnect(ctx context.Context, p profile) (*tunnel, error) {
	limit := time.Now().Add(reconnectLimit)
	for pause := time.Second; ; pause = min(pause*2, 10*time.Second) {
		t, err := connect(ctx, p)
		if err == nil || errors.Is(err, client.ErrAuth) || time.Now().After(limit) {
			return t, err
		}
		select {
		case <-ctx.Done():
			return nil, ctx.Err()
		case <-time.After(pause):
		}
	}
}

type loginRefused struct{}

func (loginRefused) Error() string { return "the server refused the login: authentication failed" }
func (loginRefused) Unwrap() error { return client.ErrAuth }

// plain turns a failure into words for the person at the computer.
func plain(err error) error {
	switch {
	case errors.Is(err, client.ErrAuth):
		return loginRefused{}
	case errors.Is(err, context.DeadlineExceeded):
		return errors.New("timed out waiting for the server")
	}
	return err
}
