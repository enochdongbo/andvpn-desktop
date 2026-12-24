## AndVPN Desktop 0.1.40

**Windows / macOS / Linux**

### What is new

- **All versions** (Settings → About): see earlier releases and go back to one if a new version does not work. Your profiles are kept.
- OpenConnect on all computers, and IKEv2 and SoftEther on Windows, are marked **Not proven**: you can try them, but do not rely on them yet. IKEv2 and SoftEther are not available on Mac or Linux.
- OpenVPN on Mac and Linux shows connected only once the connection is really up.
- Mac: WireGuard now comes with the engine parts it needs.
- The app claims only `.andvpn` files; `.ovpn` and `.conf` are offered under Open with.

### Install

- **Windows:** `AndVPN_0.1.40_x64-setup.exe`
- **macOS:** open the DMG → **Install AndVPN** (not AndVPN.app from the disk image) → `/Applications/AndVPN.app`
  - Then Spotlight: **Cmd+Space** → type `AndVPN`
- **Linux:** `AndVPN_0.1.40_x64.deb` or AppImage

### Maintainers

Apple notarization + Azure Trusted Signing remain **optional**. Updater minisign key required. See `docs/CODE_SIGNING.md`.
