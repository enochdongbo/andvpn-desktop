# AndVPN Desktop

Cross-platform **meta-protocol** VPN client (**Tauri v2 + Rust + Vue 3**).

AndVPN is **not** a VPN protocol — it orchestrates **WireGuard, OpenVPN, IKEv2/IPSec, OpenConnect, SoftEther, and V2Ray** from one `.andvpn` config + session API (`https://vpn.andgroupco.com`).

Targets **Windows + macOS + Linux** from one codebase. Shared: UI, import, protocol pick, session heartbeat. Per-OS: thin helpers that shell out to **system engines** or optional sidecars (not a fat multi-engine MSI/DMG).

## Protocol matrix (API / web)

| Protocol | Config shape | Windows | macOS | Linux | Desktop now |
|---|---|---|---|---|---|
| **WIREGUARD** | `[Interface]`/`[Peer]` `.conf` | elevate `wireguard.exe /installtunnelservice` | Packet Tunnel NE IPC stub | `wg-quick` (root / `ANDVPN_ALLOW_ROOTLESS`) | **Ready: Windows + Linux helper**; macOS planned |
| **OPENVPN** | `.ovpn` | elevate Community `openvpn.exe` + log wait | NE IPC stub | `openvpn` process helper (root) | **Ready: Windows**; Linux helper; macOS planned |
| **IPSEC** | JSON / mobileconfig | RAS planned | `NEVPNProtocolIKEv2` planned | strongSwan planned | Planned |
| **V2RAY** | JSON (VMess/VLESS/Xray) | optional `xray` planned | NE engine slot | optional `xray` planned | Planned |
| **SOFTETHER** | JSON account fields | `vpncmd` planned | optional | SoftEther planned | Planned |
| **OPENCONNECT** | XML / AnyConnect-style | optional planned | NE slot | detect binary; argv planned | Planned (Linux detects) |

Bundle fetch advertises `protocols=WIREGUARD,OPENVPN,V2RAY,IPSEC,SOFTETHER,OPENCONNECT` (desktop clientType).

## Platform support plan

| OS | Approach |
|---|---|
| **Windows** | Elevate system installs (WireGuard, OpenVPN Community, SoftEther). Built-in RAS for IKEv2. Optional Xray/OpenConnect sidecars. |
| **macOS** | Never tunnel from the webview — invoke Packet Tunnel **Network Extension** companion (same pattern as `andvpn-ios-macos`). IPC stubs: `startTunnel` / `stopTunnel` / `tunnelStatus`. |
| **Linux** | Process helpers: `wg-quick`, `openvpn`, NetworkManager, optional `xray` / SoftEther / OpenConnect. **No interactive sudo** (GUI hang). |

## Size strategy (slim client)

- Base app = **orchestrator only** (Tauri + Vue + Rust session/import/status).
- Prefer **system-installed** engines; optional protocol packs / lazy download later — do **not** embed WG+OpenVPN+Xray in base MSI/DMG.
- No heavy UI kits; strip unused Tauri plugins; release profile already uses `lto`, `strip`, `codegen-units=1`, `panic=abort`.
- Config import + capability list stay in-process; tunnels stay out-of-process.

## Dev

```bash
cd web/andvpn/andvpn-desktop
npm install
npm run start:vite   # UI only
npm run start        # Tauri (native helpers)
npm run typecheck
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml --lib
```

### Quick test (Windows WireGuard)

1. Install [WireGuard for Windows](https://www.wireguard.com/install/).
2. Settings → import multi-protocol `.andvpn` **or** a WG `.conf`.
3. Connect → approve UAC → status shows live tunnel (`stub: false`).

### Quick test (Windows OpenVPN)

1. Install **[OpenVPN Community for Windows](https://openvpn.net/community-downloads/)** (not OpenVPN Connect) so `C:\Program Files\OpenVPN\bin\openvpn.exe` exists, plus TAP/Wintun from that installer.
2. Import a complete `.ovpn` / multi-protocol `.andvpn` with an OPENVPN entry (real certs — no “will be inserted here” placeholders).
3. Select **OpenVPN** → Connect → approve the administrator prompt.
4. App waits up to ~90s for log line `Initialization Sequence Completed`, then status is live (`stub: false`).
5. Disconnect → elevated `taskkill` stops the process and removes the temp profile under `%LOCALAPPDATA%\AndVPN\OpenVPN\`.
6. If Community is missing, expect a clear install URL error (not a silent stub success).

## Git identity

Owner: `enochdongbo`. Before commit/push: `gsu enochdongbo`. Never stage `.env` or private keys.
