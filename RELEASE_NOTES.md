## AndVPN Desktop 0.1.28

**Production — Windows / macOS / Linux**

### Self-contained engines (Mac OpenVPN fix)

- **OpenVPN + Xray ship inside the app** — no Homebrew/apt “install OpenVPN first”.
- Mac Connect no longer fails with `openvpn not found` when OpenVPN is selected.
- Prefer **V2Ray** when the profile includes it (bundled Xray). OpenVPN uses the bundled binary when you pick it.
- Optional `engine-openvpn-*.tar.gz` sidecars on the release for first-connect fallback.

### Also in this line

- **0.1.27:** Language / Appearance split, update marquee, Mac chrome.
- **0.1.25–0.1.26:** Profile Share sheet.
- Same-version updater guard; Install AndVPN on unsigned Mac DMGs.

### Install

- **Windows:** `AndVPN_0.1.28_x64-setup.exe`
- **macOS:** `AndVPN_0.1.28_arm64.dmg` / `_x64.dmg` → **Install AndVPN**
- **Linux:** `AndVPN_0.1.28_x64.deb` or AppImage

### Maintainers

Apple notarization + Azure Trusted Signing remain **optional**. Updater minisign key required. See `docs/CODE_SIGNING.md`.
