package main

import (
	"fmt"
	"os/exec"
	"strings"
)

// routerBlocksIPv6 is false because veepin v1.0.0 writes route(8)'s -inet6 in
// front of the command, which macOS refuses. We add those routes ourselves.
const routerBlocksIPv6 = false

var ipv6Halves = []string{"::/1", "8000::/1"}

func ipv6Route(action, half string) error {
	args := []string{"-n", action, "-inet6", "-net", half}
	if action == "add" {
		args = append(args, "::1", "-reject")
	}
	out, err := exec.Command("route", args...).CombinedOutput()
	if err != nil {
		return fmt.Errorf("route %s: %v: %s", strings.Join(args, " "), err, strings.TrimSpace(string(out)))
	}
	return nil
}

// blockIPv6 refuses IPv6 while the tunnel, which carries only IPv4, is up, so
// that nothing goes around it. It returns how to take the block away again.
func blockIPv6() (func() error, error) {
	var added []string
	undo := func() error {
		var first error
		for _, half := range added {
			if err := ipv6Route("delete", half); err != nil && first == nil {
				first = err
			}
		}
		return first
	}
	for _, half := range ipv6Halves {
		if err := ipv6Route("add", half); err != nil {
			_ = undo()
			return nil, err
		}
		added = append(added, half)
	}
	return undo, nil
}
