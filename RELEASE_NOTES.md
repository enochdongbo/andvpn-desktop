## AndVPN Desktop 0.1.45

**Windows / macOS / Linux**

### What is new

- **Security fix, please update.** A profile file from someone else can no
  longer run commands on your computer, and the Windows network helper now takes
  a random password and runs only what the app needs.
- A profile with its own `up`, `down`, `plugin` or `PostUp` lines is now
  refused. AndVPN profiles have none.
- SoftEther and IKEv2 on Mac and Linux are still **Not proven**.
- If a connection drops, the app may still say Connected. A fix is coming.

### Install

- **Windows:** `AndVPN_0.1.45_x64-setup.exe`
- **macOS:** open the DMG → **Install AndVPN** (not AndVPN.app from the disk image) → `/Applications/AndVPN.app`
  - Then Spotlight: **Cmd+Space** → type `AndVPN`
- **Linux:** `AndVPN_0.1.45_x64.deb` or AppImage

### Maintainers

Apple notarization + Azure Trusted Signing remain **optional**. Updater minisign key required. See `docs/CODE_SIGNING.md`.
