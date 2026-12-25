// Command andvpn-softether is AndVPN's SoftEther tunnel on macOS and Linux. It
// runs as root and stays up until the stop file appears or it is told to end.
//
// It prints one line the app reads: "CONNECTED <interface>" or "ERROR <why>".
package main

import (
	"context"
	"errors"
	"flag"
	"fmt"
	"os"
	"os/signal"
	"syscall"
	"time"
)

func main() {
	profilePath := flag.String("profile", "", "file with the SoftEther profile")
	stopPath := flag.String("stop", "", "disconnect when this file appears")
	flag.Parse()

	if err := run(*profilePath, *stopPath); err != nil {
		fmt.Println("ERROR", err)
		os.Exit(1)
	}
}

func run(profilePath, stopPath string) error {
	if profilePath == "" || stopPath == "" {
		return errors.New("-profile and -stop are required")
	}
	text, err := os.ReadFile(profilePath)
	if err != nil {
		return err
	}
	p, err := parseProfile(string(text))
	if err != nil {
		return err
	}

	ctx, stop := signal.NotifyContext(context.Background(), syscall.SIGINT, syscall.SIGTERM, syscall.SIGHUP)
	defer stop()
	ctx, cancel := context.WithCancel(ctx)
	defer cancel()
	go watch(ctx, stopPath, cancel)

	t, err := connect(ctx, p)
	if err != nil {
		return err
	}
	for {
		fmt.Println("CONNECTED", t.name)
		lost := t.session.Wait(ctx)
		t.close()
		if ctx.Err() != nil {
			fmt.Println("DISCONNECTED")
			return nil
		}
		fmt.Println("WARNING connection lost, reconnecting:", lost)
		if t, err = reconnect(ctx, p); err != nil {
			if ctx.Err() != nil {
				return nil
			}
			return err
		}
	}
}

// watch ends the tunnel when the app asks, so that disconnecting does not need
// a second administrator approval.
func watch(ctx context.Context, path string, cancel context.CancelFunc) {
	tick := time.NewTicker(300 * time.Millisecond)
	defer tick.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-tick.C:
			if _, err := os.Stat(path); err == nil {
				cancel()
				return
			}
		}
	}
}
