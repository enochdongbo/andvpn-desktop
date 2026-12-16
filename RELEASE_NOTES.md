## AndVPN Desktop 0.1.38

**Production — Windows / macOS / Linux**

### Configuration file importing

- Native `.andvpn` files open and import directly as the preferred profile format.
- `.conf`, `.ovpn`, `.json`, and `.txt` files show an explicit format choice before import: AndVPN, WireGuard, or OpenVPN where applicable.
- Double-click/Open-with, Finder/Explorer launch, and drag/drop now use the same importer and surface file-read errors clearly.

### macOS file opening

- Added macOS document association coverage for `.andvpn`, `.conf`, `.ovpn`, `.json`, and `.txt`.
- Opened files are queued until the desktop UI is ready, preventing startup-time imports from disappearing.

### Install

- **Windows:** `AndVPN_0.1.38_x64-setup.exe`
- **macOS:** open the DMG → **Install AndVPN** (not AndVPN.app from the disk image) → `/Applications/AndVPN.app`
  - Then Spotlight: **Cmd+Space** → type `AndVPN`
- **Linux:** `AndVPN_0.1.38_x64.deb` or AppImage

### Maintainers

Apple notarization + Azure Trusted Signing remain **optional**. Updater minisign key required. See `docs/CODE_SIGNING.md`.
