## AndVPN Desktop 0.1.19

**Production — Windows / macOS / Linux**

### Install (AndVPN UI — no Terminal helpers)

- **Windows:** download `AndVPN_0.1.19_x64-setup.exe` → if SmartScreen: More info → Run anyway → launch → **Continue anyway** if shown.
- **macOS:** download `AndVPN_0.1.19_arm64.dmg` or `_x64.dmg` → drag to Applications → open. If blocked before UI: Privacy & Security → Open Anyway → reopen → **Continue anyway**. Quarantine clears in the background.
- **Linux (Ubuntu/Debian):** download `AndVPN_0.1.19_x64.deb` → open/install. Other distros: AppImage.

### Connect

- Import your `.andvpn` → **Connect**. Defaults to **V2Ray** when available.
- Settings hub: V2Box-inspired tunnel, DNS, routing, and geo panels (prefs persist).

### Maintainers

Apple notarization + Azure Trusted Signing are **optional** for publish. Updater minisign key remains required. See `docs/CODE_SIGNING.md`.
