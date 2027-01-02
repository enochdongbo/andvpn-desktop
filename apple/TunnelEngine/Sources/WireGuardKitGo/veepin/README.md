# veepin (part)

OpenVPN, AnyConnect/OpenConnect and SSTP clients from
[xen0bit/veepin](https://github.com/xen0bit/veepin) v1.0.0, commit
`9a7c1624b3e0e753f0247827c7f60f9bac311be9`, MIT licence (`LICENSE`).

Our changes: only the packages these three need, without their tests;
`dataplane/tun_shared.go` replaces the per-system tunnel files;
`openvpn.ParseConfig` and `client.Monitor` are added; OpenVPN reads the DNS
servers it is given; the `_other.go` files are used on every system;
`go.mod` lists the versions our engine already uses.

It is a young project, so `loginvpn/interop_test.go` runs our use of it against
the real OpenVPN, ocserv and SoftEther servers on every push.
