## AndVPN Desktop 0.1.21

**Production — Windows / macOS / Linux**

### Install (AndVPN UI — no Terminal helpers)

- **Windows:** download `AndVPN_0.1.21_x64-setup.exe` → if SmartScreen: More info → Run anyway → launch → **Continue anyway** if shown.
- **macOS:** download `AndVPN_0.1.21_arm64.dmg` or `_x64.dmg` → open DMG → double-click **Install AndVPN** (do not open AndVPN.app from the disk image). Install AndVPN copies to Applications, clears quarantine, and launches AndVPN → **Continue anyway** if shown. If Install AndVPN is blocked once: Privacy & Security → Open Anyway, then run it again.
- **Linux (Ubuntu/Debian):** download `AndVPN_0.1.21_x64.deb` → open/install. Other distros: AppImage.

### Connect

- Import your `.andvpn` → **Connect**. Defaults to **V2Ray** when available.
- Settings hub: V2Box-inspired focused sub-pages (network + app) with back navigation; prefs persist.
- First-run UI language follows OS locale when unset; Appearance overrides remain sticky.

### Maintainers

Apple notarization + Azure Trusted Signing remain **optional** for publish. Updater minisign key remains required. See `docs/CODE_SIGNING.md`.
