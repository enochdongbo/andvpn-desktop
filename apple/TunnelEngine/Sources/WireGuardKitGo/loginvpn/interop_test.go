//go:build interop

package loginvpn

// Connects to the real OpenVPN, ocserv and SoftEther servers, sends a ping
// through each tunnel and waits for the answer. Needs root and the three
// servers installed; see .github/workflows/ci.yml.

import (
	"crypto/rand"
	"crypto/rsa"
	"crypto/x509"
	"crypto/x509/pkix"
	"encoding/pem"
	"fmt"
	"io"
	"math/big"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

type authority struct {
	cert *x509.Certificate
	key  *rsa.PrivateKey
	pem  string
}

func issue(t *testing.T, ca *authority, name string, usage x509.ExtKeyUsage) (string, string, *authority) {
	t.Helper()
	key, _ := rsa.GenerateKey(rand.Reader, 2048) // SoftEther takes only RSA
	serial, _ := rand.Int(rand.Reader, big.NewInt(1<<62))
	c := &x509.Certificate{
		SerialNumber: serial, Subject: pkix.Name{CommonName: name},
		NotBefore: time.Now().Add(-time.Hour), NotAfter: time.Now().Add(24 * time.Hour),
		KeyUsage: x509.KeyUsageDigitalSignature, DNSNames: []string{name},
	}
	parent, signer := c, key
	if ca == nil {
		c.IsCA, c.BasicConstraintsValid, c.KeyUsage, c.DNSNames = true, true, x509.KeyUsageCertSign|x509.KeyUsageCRLSign, nil
	} else {
		c.ExtKeyUsage, parent, signer = []x509.ExtKeyUsage{usage}, ca.cert, ca.key
	}
	der, err := x509.CreateCertificate(rand.Reader, c, parent, &key.PublicKey, signer)
	if err != nil {
		t.Fatal(err)
	}
	parsed, _ := x509.ParseCertificate(der)
	raw, _ := x509.MarshalPKCS8PrivateKey(key)
	certPEM := string(pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: der}))
	keyPEM := string(pem.EncodeToMemory(&pem.Block{Type: "PRIVATE KEY", Bytes: raw}))
	return certPEM, keyPEM, &authority{parsed, key, certPEM}
}

func write(t *testing.T, dir, name, text string) string {
	t.Helper()
	path := filepath.Join(dir, name)
	if err := os.WriteFile(path, []byte(text), 0o644); err != nil {
		t.Fatal(err)
	}
	return path
}

func serve(t *testing.T, name string, args ...string) {
	t.Helper()
	cmd := exec.Command(name, args...)
	log, _ := os.CreateTemp(t.TempDir(), "log")
	cmd.Stdout, cmd.Stderr = log, log
	if err := cmd.Start(); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		cmd.Process.Kill()
		cmd.Wait()
		if t.Failed() {
			text, _ := os.ReadFile(log.Name())
			t.Logf("%s said:\n%s", name, text)
		}
	})
}

func start(t *testing.T, cfg Config) *Tunnel {
	t.Helper()
	var tunnel *Tunnel
	var err error
	for try := 0; try < 10; try++ { // the server may still be starting
		if tunnel, err = Start(cfg); err == nil {
			t.Cleanup(tunnel.Stop)
			return tunnel
		}
		time.Sleep(time.Second)
	}
	t.Fatalf("could not connect: %v", err)
	return nil
}

// phone stands in for the system tunnel.
type phone struct{ out, in chan []byte }

func (p *phone) Read(b []byte) (int, error) {
	pkt, ok := <-p.out
	if !ok {
		return 0, io.EOF
	}
	return copy(b, pkt), nil
}

func (p *phone) Write(b []byte) (int, error) {
	select {
	case p.in <- append([]byte(nil), b...):
	default:
	}
	return len(b), nil
}

func (p *phone) Close() error { return nil }

func sum(b []byte) uint16 {
	var s uint32
	for i := 0; i+1 < len(b); i += 2 {
		s += uint32(b[i])<<8 | uint32(b[i+1])
	}
	for s > 0xffff {
		s = s>>16 + s&0xffff
	}
	return ^uint16(s)
}

func ping(from, to string, n byte) []byte {
	p := make([]byte, 28+32)
	p[0], p[3], p[8], p[9] = 0x45, byte(len(p)), 64, 1
	copy(p[12:], net.ParseIP(from).To4())
	copy(p[16:], net.ParseIP(to).To4())
	c := sum(p[:20])
	p[10], p[11] = byte(c>>8), byte(c)
	p[20], p[25], p[27] = 8, 77, n
	c = sum(p[20:])
	p[22], p[23] = byte(c>>8), byte(c)
	return p
}

func expectPing(t *testing.T, p *phone, from, to string) {
	t.Helper()
	deadline := time.After(20 * time.Second)
	for n := byte(1); ; n++ {
		p.out <- ping(from, to, n)
		again := time.After(time.Second)
	wait:
		for {
			select {
			case b := <-p.in:
				if len(b) >= 28 && b[9] == 1 && b[20] == 0 && net.IP(b[12:16]).String() == to {
					return
				}
			case <-again:
				break wait
			case <-deadline:
				t.Fatalf("no answer from %s", to)
			}
		}
	}
}

func check(t *testing.T, cfg Config, gateway string) (*Tunnel, *phone) {
	t.Helper()
	tunnel := start(t, cfg)
	p := &phone{make(chan []byte, 8), make(chan []byte, 64)}
	tunnel.Attach(p)
	expectPing(t, p, tunnel.Info.Address, gateway)
	if cfg.Protocol == "OPENVPN" && len(tunnel.Info.DNS) != 1 {
		t.Errorf("the server's DNS was not read: %+v", tunnel.Info)
	}
	// The reply can arrive here a moment before it is counted.
	s := tunnel.Status()
	for i := 0; i < 100 && s.Received == 0; i++ {
		time.Sleep(20 * time.Millisecond)
		s = tunnel.Status()
	}
	if !s.Running || s.Received == 0 || s.Sent == 0 {
		t.Errorf("status %+v", s)
	}
	t.Logf("%s works: %+v", cfg.Protocol, tunnel.Info)
	return tunnel, p
}

func refused(t *testing.T, cfg Config, want string) {
	t.Helper()
	tunnel, err := Start(cfg)
	if err == nil {
		tunnel.Stop()
		t.Fatalf("connected, but should have been refused (%s)", want)
	}
	if !strings.Contains(err.Error(), want) {
		t.Errorf("got %q, want %q", err, want)
	}
}

func trust(t *testing.T, ca *authority) {
	testRoots = x509.NewCertPool()
	testRoots.AddCert(ca.cert)
	t.Cleanup(func() { testRoots = nil })
}

func TestOpenVPN(t *testing.T) {
	dir := t.TempDir()
	_, _, ca := issue(t, nil, "test ca", 0)
	cert, key, _ := issue(t, ca, "server", x509.ExtKeyUsageServerAuth)
	mine, myKey, _ := issue(t, ca, "device-1", x509.ExtKeyUsageClientAuth)
	static, err := exec.Command("openvpn", "--genkey", "secret", "/dev/stdout").Output()
	if err != nil {
		t.Fatal(err)
	}
	conf := write(t, dir, "server.conf", fmt.Sprintf(`port 21194
proto udp
dev tun91
topology subnet
server 10.91.0.0 255.255.255.0
ca %s
cert %s
key %s
dh none
tls-crypt %s
cipher AES-256-GCM
data-ciphers AES-256-GCM
auth SHA256
keepalive 10 60
push "dhcp-option DNS 10.91.0.1"
`, write(t, dir, "ca", ca.pem), write(t, dir, "cert", cert), write(t, dir, "key", key), write(t, dir, "tc", string(static))))
	serve(t, "openvpn", conf)
	// The same settings as the profiles our site makes.
	profile := func(ca string) Config {
		return Config{Protocol: "OPENVPN", Profile: fmt.Sprintf(`client
dev tun
proto udp
remote 127.0.0.1 21194 udp
remote-cert-tls server
cipher AES-256-GCM
data-ciphers AES-256-GCM
auth SHA256
tls-version-min 1.2
<ca>
%s</ca>
<cert>
%s</cert>
<key>
%s</key>
<tls-crypt>
%s</tls-crypt>
`, ca, mine, myKey, static)}
	}
	renewAfter = 6 * time.Second
	tunnel, p := check(t, profile(ca.pem), "10.91.0.1")
	time.Sleep(9 * time.Second) // at least one renewal
	expectPing(t, p, tunnel.Info.Address, "10.91.0.1")
	tunnel.Stop()

	_, _, other := issue(t, nil, "someone else", 0)
	refused(t, profile(other.pem), "")
}

func TestOpenConnect(t *testing.T) {
	dir := t.TempDir()
	_, _, ca := issue(t, nil, "test ca", 0)
	cert, key, _ := issue(t, ca, "localhost", x509.ExtKeyUsageServerAuth)
	users := filepath.Join(dir, "users")
	add := exec.Command("ocpasswd", "-c", users, "device-1")
	add.Stdin = strings.NewReader("right\nright\n")
	if out, err := add.CombinedOutput(); err != nil {
		t.Fatalf("%v %s", err, out)
	}
	conf := write(t, dir, "ocserv.conf", fmt.Sprintf(`auth = "plain[passwd=%s]"
tcp-port = 24443
udp-port = 24443
run-as-user = nobody
run-as-group = nogroup
socket-file = /run/andvpn-test.sock
tls-priorities = "NORMAL:%%SERVER_PRECEDENCE:%%COMPAT:-VERS-SSL3.0:-VERS-TLS1.0:-VERS-TLS1.1"
log-level = 3
auth-timeout = 40
cisco-client-compat = true
server-cert = %s
server-key = %s
isolate-workers = false
max-clients = 8
max-same-clients = 4
keepalive = 60
dpd = 60
cookie-timeout = 300
device = ocs
predictable-ips = true
ipv4-network = 10.92.0.0
ipv4-netmask = 255.255.255.0
dns = 10.92.0.1
max-ban-score = 0
`, users, write(t, dir, "cert", cert), write(t, dir, "key", key)))
	serve(t, "ocserv", "-f", "-c", conf)
	profile := func(password string) Config {
		return Config{Protocol: "OPENCONNECT", Profile: "server = localhost\nport = 24443\nuser = device-1\npassword = " + password}
	}
	trust(t, ca)
	check(t, profile("right"), "10.92.0.1")
	refused(t, profile("wrong"), "authentication failed")
	testRoots = nil
	refused(t, profile("right"), "certificate")
}

func TestSoftEther(t *testing.T) {
	dir := t.TempDir()
	_, _, ca := issue(t, nil, "test ca", 0)
	cert, _, a := issue(t, ca, "localhost", x509.ExtKeyUsageServerAuth)
	key := string(pem.EncodeToMemory(&pem.Block{Type: "RSA PRIVATE KEY", Bytes: x509.MarshalPKCS1PrivateKey(a.key)}))
	// The server runs in a container named softether; see ci.yml.
	for name, text := range map[string]string{"cert.cer": cert, "key.key": key} {
		if out, err := exec.Command("docker", "cp", write(t, dir, name, text), "softether:/tmp/"+name).CombinedOutput(); err != nil {
			t.Fatalf("%v %s", err, out)
		}
	}
	ready := false
	for try := 0; try < 6 && !ready; try++ {
		setup := exec.Command("timeout", "30", "docker", "exec", "-i", "softether",
			"vpncmd", "localhost", "/SERVER", "/PASSWORD:testadmin")
		setup.Stdin = strings.NewReader(`SstpEnable yes
ServerCertSet /LOADCERT:/tmp/cert.cer /LOADKEY:/tmp/key.key
Hub DEFAULT
UserCreate device-1 /GROUP:none /REALNAME:none /NOTE:none
UserPasswordSet device-1 /PASSWORD:right
SecureNatEnable
UserGet device-1
exit
`)
		out, _ := setup.CombinedOutput()
		ready = strings.Contains(string(out), "|device-1")
		if !ready {
			t.Logf("server not ready yet:\n%s", out)
			time.Sleep(3 * time.Second)
		}
	}
	if !ready {
		t.Fatal("could not set up the SoftEther server")
	}
	profile := func(password string) Config {
		return Config{Protocol: "SOFTETHER", Profile: "string Hostname localhost\nuint Port 5555\nstring HubName DEFAULT\nstring Username device-1\nstring PlainPassword " + password}
	}
	trust(t, ca)
	check(t, profile("right"), "192.168.30.1")
	refused(t, profile("wrong"), "authentication failed")
	testRoots = nil
	refused(t, profile("right"), "certificate")
}
