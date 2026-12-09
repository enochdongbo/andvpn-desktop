## AndVPN Desktop 0.1.29

**Production — Windows / macOS / Linux**

### Profiles chrome + self-contained engines

- Profiles proto strip badge: **AND** (AndVPN brand) instead of **V2**; label centered in the strip.
- **OpenVPN + WireGuard tools + Xray** ship inside the app (per-OS ABI) — no Homebrew/apt “install … first” for Ready protocols.
- Mac/Win/Linux Connect uses bundled engines (bundle → app-data sidecar → PATH).
- Includes Node 24 Actions runtime fix from `207c744`.

### Also in this line

- **0.1.28:** Self-contained OpenVPN + Xray; Mac openvpn-not-found fix.
- **0.1.27:** Language / Appearance split, update marquee, Mac chrome.
- **0.1.25–0.1.26:** Profile Share sheet.
- Same-version updater guard; Install AndVPN on unsigned Mac DMGs.

### Install

- **Windows:** `AndVPN_0.1.29_x64-setup.exe`
- **macOS:** `AndVPN_0.1.29_arm64.dmg` / `_x64.dmg` → **Install AndVPN**
- **Linux:** `AndVPN_0.1.29_x64.deb` or AppImage

### Maintainers

Apple notarization + Azure Trusted Signing remain **optional**. Updater minisign key required. See `docs/CODE_SIGNING.md`.
