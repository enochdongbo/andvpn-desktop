package main

import "C"
import (
	"os"
	"strconv"

	"github.com/xtls/xray-core/common/platform"
)

// AndVpnSetXrayTunnel tells Xray which system tunnel to read. Go copies the
// environment when it starts, so setenv from Swift would come too late.
//
//export AndVpnSetXrayTunnel
func AndVpnSetXrayTunnel(fd int32) {
	os.Setenv(platform.TunFdKey, strconv.Itoa(int(fd)))
}
