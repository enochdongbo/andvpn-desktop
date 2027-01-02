# TunnelEngine

One engine for WireGuard, disguised WireGuard (AmneziaWG) and V2Ray (Xray) on
iPhone and iPad. An app extension can hold only one Go runtime, so they are
built together.

Copied from [amnezia-vpn/amneziawg-apple](https://github.com/amnezia-vpn/amneziawg-apple)
tag `v3.1.20260814`, commit `fe2e2d7ebb835a0a2ad1d8de75094a6de134da4d`, MIT
licence (`COPYING`). The Go modules it uses are pinned in `go.mod` and `go.sum`;
Xray-core is MPL-2.0.

OpenVPN, OpenConnect and SoftEther come from `veepin` (see its own README) and
are driven by `loginvpn`, which `api-login.go` offers to the app.

Our changes: `Package.swift`, `api-andvpn.go`, one line for it in
`wireguard.h`, and the iOS Simulator platform in the `Makefile`.
