module github.com/ekddigital/andvpn-desktop/helpers/tunnel

go 1.27.0

require github.com/xen0bit/veepin v1.0.0

require (
	golang.org/x/crypto v0.57.0 // indirect
	golang.org/x/net v0.60.0 // indirect
	golang.org/x/sys v0.48.0 // indirect
)

replace github.com/xen0bit/veepin => ../third_party/veepin
