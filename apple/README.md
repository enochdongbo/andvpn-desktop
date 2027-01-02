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

## Not done

- No protocol has carried real traffic in this build yet.
- The Intel half builds but has never run on an Intel Mac.
- Not uploaded: the archive is signed for development only.
