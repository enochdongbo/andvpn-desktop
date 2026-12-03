# AndVPN Desktop

Cross-platform desktop client for AndVPN (**Tauri v2 + Rust + Vue 3 + TypeScript**).

Replaces the separate Windows (C# / WinUI) and macOS (Swift) shells with one codebase. Mobile Android/iOS apps stay as-is; desktop reuses the same `.andvpn` config + session API contracts.

**Path:** `web/andvpn/andvpn-desktop` (sibling of `andvpn-windows`, `andvpn-ios-macos`, `andvpn-android`).

## Dev

Prerequisites: Node 22+, Rust (stable), [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
cd web/andvpn/andvpn-desktop
npm install
npm run start:vite   # browser UI only (http://127.0.0.1:1420)
npm run start        # native window via `tauri dev`
```

Useful checks:

```bash
npm run typecheck
npm run build
```

## Architecture (lean)

| Layer | Responsibility |
|---|---|
| Vue UI | Connect / servers / settings shells, i18n (EN + zh) |
| Tauri commands | `vpn_status`, `vpn_connect`, `vpn_disconnect`, `vpn_list_servers` |
| Rust `vpn` module | Session API client + in-process status stub |
| Platform helpers *(TODO)* | WireGuard/Wintun, OpenVPN elevated process, macOS Packet Tunnel NE, Xray |

Real tunnels need elevation / companion binaries. The current connect path is an honest **stub** that tracks UI state and optionally hits session start/end.

## Config / API (from existing clients)

- Base URL: `https://vpn.andgroupco.com`
- Import: `.andvpn` JSON (v1 full / v2 manifest) or `andvpn://` base64url
- Session: `POST /api/vpn/session/start|heartbeat|end`
- Protocols: WireGuard, OpenVPN, IKEv2, SoftEther, V2Ray (+ OpenConnect on mobile)

## Git identity

Owner: `enochdongbo`. Before commit/push: `gsu enochdongbo`, then verify `git config user.name` / `user.email`. Never stage `.env`.
