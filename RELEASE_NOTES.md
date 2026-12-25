## AndVPN Desktop 0.1.44

**Windows / macOS / Linux**

### What is new

- **SoftEther** and **IKEv2** on Mac and Linux, marked **Not proven**: tested
  against test servers, not yet on a real computer with our server.
- IKEv2 needs UDP ports 500 and 4500; some networks block them.
- On Linux use the `.deb` for WireGuard Plus, SoftEther and IKEv2; the AppImage
  may not connect.
- If a connection drops, the app may still say Connected. Check after a network
  change. A fix is coming.

### Install

- **Windows:** `AndVPN_0.1.44_x64-setup.exe`
- **macOS:** open the DMG → **Install AndVPN** (not AndVPN.app from the disk image) → `/Applications/AndVPN.app`
  - Then Spotlight: **Cmd+Space** → type `AndVPN`
- **Linux:** `AndVPN_0.1.44_x64.deb` or AppImage

### Maintainers

Apple notarization + Azure Trusted Signing remain **optional**. Updater minisign key required. See `docs/CODE_SIGNING.md`.
