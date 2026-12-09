## AndVPN Desktop 0.1.25

**Production — Windows / macOS / Linux**

### Profiles

- Denser V2Box-style rows: protocol strip, name, masked `host:port`, **in-row ms ping** (or Fail), rename + remove.
- Toolbar: **Sort by** Default / Name / Ping (tap to cycle) and **Ping All**.
- Rename stays disabled while that profile is connected; expiry remains one clear line on Connect.

### Also in this line

- **0.1.23:** same-version updater guard (no “Update available” when already on that build).
- Settings hub; first-run UI language follows OS locale when unset.
- Mac: open **Install AndVPN** from the DMG first (unsigned interim).

### Install

- **Windows:** `AndVPN_0.1.24_x64-setup.exe`
- **macOS:** `AndVPN_0.1.24_arm64.dmg` / `_x64.dmg` → **Install AndVPN**
- **Linux:** `AndVPN_0.1.24_x64.deb` or AppImage

### Maintainers

Apple notarization + Azure Trusted Signing remain **optional**. Updater minisign key required. See `docs/CODE_SIGNING.md`.
