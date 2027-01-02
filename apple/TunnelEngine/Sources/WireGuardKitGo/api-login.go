package main

/*
#include <stdint.h>
*/
import "C"
import (
	"encoding/binary"
	"encoding/json"
	"errors"
	"os"
	"sync"

	"github.com/amnezia-vpn/amneziawg-apple/loginvpn"
	"golang.org/x/sys/unix"
)

var (
	loginMu     sync.Mutex
	loginTunnel *loginvpn.Tunnel
)

func loginReply(v any) *C.char {
	text, _ := json.Marshal(v)
	return C.CString(string(text))
}

// AndVpnLoginStart signs in. It answers with the tunnel's address, or
// {"error": "..."}. It blocks for up to 18 seconds.
//
//export AndVpnLoginStart
func AndVpnLoginStart(config *C.char) *C.char {
	var cfg loginvpn.Config
	if err := json.Unmarshal([]byte(C.GoString(config)), &cfg); err != nil {
		return loginReply(map[string]string{"error": "The profile could not be read."})
	}
	AndVpnLoginStop()
	tunnel, err := loginvpn.Start(cfg)
	if err != nil {
		return loginReply(map[string]string{"error": err.Error()})
	}
	loginMu.Lock()
	loginTunnel = tunnel
	loginMu.Unlock()
	return loginReply(tunnel.Info)
}

// AndVpnLoginAttach connects the system tunnel; 0 means success.
//
//export AndVpnLoginAttach
func AndVpnLoginAttach(fd int32) int32 {
	loginMu.Lock()
	defer loginMu.Unlock()
	if loginTunnel == nil {
		return -1
	}
	// iOS owns fd, so use and later close a copy.
	own, err := unix.Dup(int(fd))
	if err != nil {
		return -1
	}
	if err := unix.SetNonblock(own, true); err != nil {
		unix.Close(own)
		return -1
	}
	loginTunnel.Attach(&utun{file: os.NewFile(uintptr(own), "utun")})
	return 0
}

// AndVpnLoginStatus answers {"running", "error", "rxBytes", "txBytes"}.
//
//export AndVpnLoginStatus
func AndVpnLoginStatus() *C.char {
	loginMu.Lock()
	tunnel := loginTunnel
	loginMu.Unlock()
	if tunnel == nil {
		return loginReply(loginvpn.Status{})
	}
	return loginReply(tunnel.Status())
}

//export AndVpnLoginStop
func AndVpnLoginStop() {
	loginMu.Lock()
	tunnel := loginTunnel
	loginTunnel = nil
	loginMu.Unlock()
	if tunnel != nil {
		tunnel.Stop()
	}
}

// utun removes and adds the 4-byte address family in front of each packet.
type utun struct {
	file *os.File
	in   []byte

	mu  sync.Mutex
	out []byte
}

func (u *utun) Read(p []byte) (int, error) {
	if len(u.in) < len(p)+4 {
		u.in = make([]byte, len(p)+4)
	}
	n, err := u.file.Read(u.in[:len(p)+4])
	if err != nil || n <= 4 {
		return 0, err
	}
	return copy(p, u.in[4:n]), nil
}

func (u *utun) Write(p []byte) (int, error) {
	if len(p) == 0 {
		return 0, errors.New("empty packet")
	}
	family := uint32(unix.AF_INET)
	if p[0]>>4 == 6 {
		family = unix.AF_INET6
	}
	u.mu.Lock()
	defer u.mu.Unlock()
	u.out = append(binary.BigEndian.AppendUint32(u.out[:0], family), p...)
	if _, err := u.file.Write(u.out); err != nil {
		return 0, err
	}
	return len(p), nil
}

func (u *utun) Close() error { return u.file.Close() }
