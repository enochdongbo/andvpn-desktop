## AndVPN Desktop 0.1.15

**Production — Windows / macOS / Linux**

- Live WireGuard, OpenVPN, OpenConnect, and V2Ray tunnels on macOS and Linux (process helpers + one-time admin elevation).
- Shared `vmess://` / `vless://` / Xray JSON prep across all platforms; Xray can download into app data on first connect.
- Release workflow publishes Windows, macOS (x64/arm64), and Linux (AppImage + deb) installers with signed updater bundles.
- Residual limits: one-time admin on macOS/Linux for WG/OpenVPN/OpenConnect; Gatekeeper until Apple notarization secrets exist; IKEv2/SoftEther remain Windows-ready / planned elsewhere.
