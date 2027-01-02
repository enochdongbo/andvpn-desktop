# AndVPN for the Mac App Store

The same Tauri app, sandboxed, connecting through a Network Extension instead of
asking for an administrator password. The website download is built as before.

```bash
cd apple
xcodegen generate
open AndVPNStore.xcodeproj    # scheme AndVPN, then Run or Archive
```

Needs Xcode, XcodeGen, Go 1.26 or newer, Rust and Node, and the Apple account of
team J4BZG4A7D2 for signing.

| Folder | What it holds |
|---|---|
| `App/` | Starts the Rust core; the Swift bridge to the VPN |
| `Tunnel/` | The packet tunnel extension |
| `TunnelEngine/` | WireGuard, Xray and the login-based engines |
| `scripts/` | Build steps Xcode runs |

`TunnelEngine/`, `Tunnel/PacketTunnelProvider.swift`,
`Tunnel/WireGuardConfigurationParser.swift` and `App/Ikev2Vpn.swift` are copied
from `andvpn-mobile/ios` (commit 7951161). Fix bugs in both.

Code for the store build is behind the Cargo feature `store` and the Vite
variable `VITE_STORE`.

The store build needs macOS 13 or later: Go 1.27, which builds the tunnel
engine, no longer supports macOS 12.

## Tested against AndVPN's server (2 January 2027, Apple chip)

| Type | Result |
|---|---|
| V2Ray, OpenVPN, SoftEther | Carry traffic |
| OpenConnect | Signs in; the server forwards nothing |
| WireGuard Plus | Handshake; nothing comes back |
| WireGuard | No handshake |
| IKEv2 | The system client gets no answer on this network |

OpenConnect and WireGuard Plus failed the same way with the engine run outside
the app. Every type is listed; Automatic skips the three that carry nothing
(`src/services/offered.ts`). A pushed private DNS address is replaced, because
SoftEther's refused every lookup.

For a test without clicking, build with `ANDVPN_EXTRA_FEATURES=selftest` and
start the app with `ANDVPN_SELFTEST=<PROTOCOL>`. Never release that build.

## Not done

- The Intel half builds but has never run on an Intel Mac.
- Not uploaded: the archive is signed for development only.
