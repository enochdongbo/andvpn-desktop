## AndVPN Desktop 0.1.16

**Production — Windows / macOS / Linux**

- **OpenVPN (all subscribers):** profile remotes first, then TCP `9443` last-resort (never nginx `:443`). DCO preferred with TAP fallback. If OpenVPN UDP/TCP are both blocked, use **V2Ray**.
- **Optional TCP-over-SSH (advanced, off by default):** only when the user sets `enabled` + `sshHost` in `%LOCALAPPDATA%\AndVPN\openvpn-ssh-fallback.json` (or env). Localhost bind only; no hardcoded hosts/keys; no silent `~/.ssh` discovery.
- Live WireGuard, OpenVPN, OpenConnect, and V2Ray tunnels on macOS and Linux (process helpers + one-time admin elevation).
- Shared `vmess://` / `vless://` / Xray JSON prep across all platforms; Xray can download into app data on first connect.
- Residual limits: one-time admin on macOS/Linux for WG/OpenVPN/OpenConnect; Gatekeeper until Apple notarization secrets exist; IKEv2/SoftEther remain Windows-ready / planned elsewhere.
