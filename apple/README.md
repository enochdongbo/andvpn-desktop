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

## Not done

- No protocol has carried real traffic in this build yet.
- Only the Apple-chip build has been made; Intel is untried.
- No distribution archive, upload or store screenshots.
