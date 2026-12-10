## AndVPN Desktop 0.1.37

**Production — Windows / macOS / Linux**

### AndVPN branding

- Updated the transparent AndVPN mark in the desktop header and favicon.
- Refreshed Windows, macOS, and Linux app icons to use the consistent shield mark without a white logo tile.

### macOS window drag

- Overlay titlebar windows can be moved again by dragging the top chrome / Connect header (AndVPN) and other tab headers.
- Header buttons (pin, QR, add, Settings back, Profiles tools) stay clickable — not drag targets.
- Light-mode surface tokens from 0.1.35 are unchanged.

### Install

- **Windows:** `AndVPN_0.1.37_x64-setup.exe`
- **macOS:** open the DMG → **Install AndVPN** (not AndVPN.app from the disk image) → `/Applications/AndVPN.app`
  - Then Spotlight: **Cmd+Space** → type `AndVPN`
- **Linux:** `AndVPN_0.1.37_x64.deb` or AppImage

### Maintainers

Apple notarization + Azure Trusted Signing remain **optional**. Updater minisign key required. See `docs/CODE_SIGNING.md`.
