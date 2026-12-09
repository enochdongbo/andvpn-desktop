## AndVPN Desktop 0.1.23

**Production — Windows / macOS / Linux**

### Fix

- **Same-version update prompt** — if the installed build is already equal to (or newer than) the release feed, Settings no longer shows **Update available** and Install will not download that build again. Compares against the UI version and the updater plugin’s current version.

### Install (AndVPN UI — no Terminal helpers)

- **Windows:** download `AndVPN_0.1.23_x64-setup.exe` → if SmartScreen: More info → Run anyway → launch → **Continue anyway** if shown.
- **macOS:** download `AndVPN_0.1.23_arm64.dmg` or `_x64.dmg` → open DMG → double-click **Install AndVPN** (do not open AndVPN.app from the disk image). Install AndVPN copies to Applications, clears quarantine, and launches AndVPN → **Continue anyway** if shown. If Install AndVPN is blocked once: Privacy & Security → Open Anyway, then run it again.
- **Linux (Ubuntu/Debian):** download `AndVPN_0.1.23_x64.deb` → open/install. Other distros: AppImage.

### Also in this line

- Compact Profiles with ping/rename (0.1.22); Settings hub; first-run UI language follows OS locale when unset.

### Maintainers

Apple notarization + Azure Trusted Signing remain **optional** for publish. Updater minisign key remains required. See `docs/CODE_SIGNING.md`.
