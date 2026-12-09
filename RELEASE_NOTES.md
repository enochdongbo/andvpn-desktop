## AndVPN Desktop 0.1.22

**Production — Windows / macOS / Linux**

### Install (AndVPN UI — no Terminal helpers)

- **Windows:** download `AndVPN_0.1.22_x64-setup.exe` → if SmartScreen: More info → Run anyway → launch → **Continue anyway** if shown.
- **macOS:** download `AndVPN_0.1.22_arm64.dmg` or `_x64.dmg` → open DMG → double-click **Install AndVPN** (do not open AndVPN.app from the disk image). Install AndVPN copies to Applications, clears quarantine, and launches AndVPN → **Continue anyway** if shown. If Install AndVPN is blocked once: Privacy & Security → Open Anyway, then run it again.
- **Linux (Ubuntu/Debian):** download `AndVPN_0.1.22_x64.deb` → open/install. Other distros: AppImage.

### Profiles

- Compact V2Box-style rows with protocol strip, host, ping, rename, and remove.
- **Ping** / **Ping All** measure real TCP latency to the profile node (or HTTP to the speed-test host when that profile is connected). Failures show Fail — never a fake ms.
- **Rename** is disabled while that profile is connected; disconnect or switch first.
- Expiry shows one clear line (e.g. “No expiry”), not duplicated lifetime copy.

### Also in this line

- Settings hub with focused sub-pages; first-run UI language follows OS locale when unset.

### Maintainers

Apple notarization + Azure Trusted Signing remain **optional** for publish. Updater minisign key remains required. See `docs/CODE_SIGNING.md`.
