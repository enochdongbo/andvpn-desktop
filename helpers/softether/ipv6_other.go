//go:build !darwin

package main

// routerBlocksIPv6: on Linux veepin's router refuses IPv6 by itself while the
// IPv4-only tunnel is up.
const routerBlocksIPv6 = true

func blockIPv6() (func() error, error) {
	return func() error { return nil }, nil
}
