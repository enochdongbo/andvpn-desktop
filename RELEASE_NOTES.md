## AndVPN Desktop 0.1.31

**Production — Windows / macOS / Linux**

### Updater + Settings polish

- Clearer in-app update errors when the Latest release feed is still publishing (`latest.json` missing).
- Settings **Privileges** copy is OS-specific (macOS no longer leads with Windows Helper wording).
- Release workflow marks **Latest** only when Publish uploads assets (incl. `latest.json`).

### Also in this line

- **0.1.30:** Mac bottom-nav stretch fix (Overlay grid/`1fr` tab bar) + traffic-light chrome.
- **0.1.29:** AND proto badge + self-contained WireGuard/OpenVPN/Xray; Node 24 Actions.
- **0.1.28:** Self-contained OpenVPN + Xray; Mac openvpn-not-found fix.

### Install

- **Windows:** `AndVPN_0.1.31_x64-setup.exe`
- **macOS:** `AndVPN_0.1.31_arm64.dmg` / `_x64.dmg` → **Install AndVPN**
- **Linux:** `AndVPN_0.1.31_x64.deb` or AppImage

### Maintainers

Apple notarization + Azure Trusted Signing remain **optional**. Updater minisign key required. See `docs/CODE_SIGNING.md`.
