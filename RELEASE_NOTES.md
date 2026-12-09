## AndVPN Desktop 0.1.18

**Production — Windows / macOS / Linux**

### Install (no Terminal)

- **Windows:** download `AndVPN_0.1.18_x64-setup.exe` → double-click → launch.
- **macOS:** download `AndVPN_0.1.18_arm64.dmg` (Apple Silicon) or `_x64.dmg` (Intel) → Open → drag to Applications → launch. If Gatekeeper says “damaged”, run `Allow-AndVPN-Install.command` once (unsigned interim until Apple notarization secrets exist).
- **Linux (Ubuntu/Debian):** download `AndVPN_0.1.18_x64.deb` → open/install. Other distros: AppImage.

### Connect

- Import your `.andvpn` → **Connect**. Defaults to **V2Ray** when available (works on filtered networks without Homebrew/`pkexec`).
- Settings hub: V2Box-inspired tunnel, DNS, routing, and geo panels (prefs persist).

### Maintainers

Apple Developer ID + notarization secrets are optional — when present, CI notarizes; otherwise unsigned DMGs + Allow-AndVPN-Install helpers ship (see `docs/CODE_SIGNING.md`).
