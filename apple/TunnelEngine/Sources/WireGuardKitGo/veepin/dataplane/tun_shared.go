package dataplane

import (
	"errors"
	"io"
	"sync"
	"sync/atomic"
)

// AndVPN: replaces the per-platform TUN files.
//
// On iOS the system owns the tunnel, it can be used only after a server has
// given an address, and it must outlive a reconnection. So there is one Device
// for the whole tunnel, and each session gets a TUN: its view of that Device.

// Device is the phone's tunnel.
type Device struct {
	mu     sync.RWMutex
	rw     io.ReadWriteCloser
	active *TUN
	closed bool

	Received atomic.Uint64
	Sent     atomic.Uint64
}

var current atomic.Pointer[Device]

// NewDevice makes the device that later OpenTUN calls use.
func NewDevice() *Device {
	d := &Device{}
	current.Store(d)
	return d
}

// Attach connects the system tunnel and starts reading packets from it.
func (d *Device) Attach(rw io.ReadWriteCloser) {
	d.mu.Lock()
	d.rw = rw
	closed := d.closed
	d.mu.Unlock()
	if closed {
		rw.Close()
		return
	}
	go func() {
		buf := make([]byte, 65535)
		for {
			n, err := rw.Read(buf)
			if err != nil {
				return
			}
			d.mu.RLock()
			t := d.active
			d.mu.RUnlock()
			if t == nil || n == 0 {
				continue
			}
			select {
			case t.in <- append([]byte(nil), buf[:n]...):
				d.Sent.Add(uint64(n))
			case <-t.done:
			}
		}
	}()
}

// Use makes t the session that sends the phone's packets.
func (d *Device) use(t *TUN) {
	d.mu.Lock()
	d.active = t
	d.mu.Unlock()
}

// Close ends the device and the session using it.
func (d *Device) Close() {
	d.mu.Lock()
	rw, t := d.rw, d.active
	d.closed, d.rw, d.active = true, nil, nil
	d.mu.Unlock()
	if rw != nil {
		rw.Close()
	}
	if t != nil {
		t.Close()
	}
}

// TUN is one session's view of the Device.
type TUN struct {
	dev  *Device
	in   chan []byte
	done chan struct{}
	once sync.Once
}

// OpenTUN returns a new view and makes it the active one.
func OpenTUN(string) (*TUN, error) {
	d := current.Load()
	if d == nil {
		return nil, errors.New("dataplane: no tunnel device")
	}
	t := &TUN{dev: d, in: make(chan []byte, 64), done: make(chan struct{})}
	d.use(t)
	return t, nil
}

// OpenTUNGSO is OpenTUN: there is no segmentation offload here.
func OpenTUNGSO(name string) (*TUN, error) { return OpenTUN(name) }

// GSO is always false.
func (t *TUN) GSO() bool { return false }

// Name names the device in log lines.
func (t *TUN) Name() string { return "andvpn" }

// Read waits for the next packet the phone sends.
func (t *TUN) Read(buf []byte) (int, error) {
	select {
	case pkt := <-t.in:
		return copy(buf, pkt), nil
	case <-t.done:
		return 0, ErrClosed
	}
}

// Write hands a packet from the server to the phone. Packets that arrive
// before the system tunnel is attached are dropped, as on any network.
func (t *TUN) Write(pkt []byte) (int, error) {
	select {
	case <-t.done:
		return 0, ErrClosed
	default:
	}
	t.dev.mu.RLock()
	defer t.dev.mu.RUnlock()
	if t.dev.rw == nil {
		return len(pkt), nil
	}
	n, err := t.dev.rw.Write(pkt)
	t.dev.Received.Add(uint64(n))
	return n, err
}

// Close ends this view only; the Device stays for the next session.
func (t *TUN) Close() error {
	t.once.Do(func() { close(t.done) })
	return nil
}
