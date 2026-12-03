# AndVPN Desktop

Cross-platform **meta-protocol** VPN client (**Tauri v2 + Rust + Vue 3**).

AndVPN is **not** a VPN protocol — it orchestrates **WireGuard, OpenVPN, IKEv2/IPSec, OpenConnect, SoftEther, and V2Ray** from one `.andvpn` config + session API (`https://vpn.andgroupco.com`).

Targets **Windows + macOS + Linux** from one codebase. Shared: UI, import, protocol pick, session heartbeat. Per-OS: thin helpers that shell out to **system engines** or optional sidecars (not a fat multi-engine MSI/DMG).

## Protocol matrix (API / web)

| Protocol | Config shape | Windows helper | macOS helper | Linux helper | Desktop now |
|---|---|---|---|---|---|
| **WIREGUARD** | `[Interface]`/`[Peer]` `.conf` | elevate `wireguard.exe /installtunnelservice` (Wintun) | Packet Tunnel NE companion | `wg-quick` / NM | **Ready on Windows**; planned elsewhere |
| **OPENVPN** | `.ovpn` profile | elevate `openvpn.exe --config` | NE + OpenVPN engine slot | `openvpn` / `nmcli` | Planned (honest error) |
| **IPSEC** | JSON / mobileconfig | RAS `Add-VpnConnection` + `rasdial` | `NEVPNProtocolIKEv2` | strongSwan / NM | Planned |
| **V2RAY** | JSON (VMess/VLESS/Xray) | optional `xray.exe run -c` | NE engine slot / sidecar | optional `xray` | Planned |
| **SOFTETHER** | JSON account fields | `vpncmd.exe` client | optional | SoftEther client | Planned |
| **OPENCONNECT** | XML / AnyConnect-style | optional `openconnect` | NE engine slot | `openconnect` | Planned |

Bundle fetch advertises `protocols=WIREGUARD,OPENVPN,V2RAY,IPSEC,SOFTETHER,OPENCONNECT` (desktop clientType).

## Platform support plan

| OS | Approach |
|---|---|
| **Windows** | Elevate system installs (WireGuard, OpenVPN Community, SoftEther). Built-in RAS for IKEv2. Optional Xray/OpenConnect sidecars. |
| **macOS** | Never tunnel from the webview — invoke Packet Tunnel **Network Extension** companion (same pattern as `andvpn-ios-macos`). |
| **Linux** | Process helpers: `wg-quick`, `openvpn`, NetworkManager, optional `xray` / SoftEther / OpenConnect. |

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
4. Cycle protocol chip to OpenVPN/etc. → expect clear “planned” / not-ready message.

## Git identity

Owner: `enochdongbo`. Before commit/push: `gsu enochdongbo`. Never stage `.env` or private keys.
