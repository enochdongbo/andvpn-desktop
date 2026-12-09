## AndVPN Desktop 0.1.34

**Production — Windows / macOS / Linux**

### Mac product fixes

- **`.andvpn` Finder icon** — branded shield document icon (AndVPNDocIcon) for arm64 + x64; UTI aligned with iOS/macOS app.
- **Menu bar** — Connect / Disconnect / Show / Quit near battery/Wi‑Fi.
- **Spotlight** — after **Install AndVPN**, Cmd+Space finds AndVPN in `/Applications` (`lsregister` + CFBundleName).
- **Live traffic** — Connect shows duration, RX/TX rates, session/today totals on Mac (Darwin netstat + Xray stats).
- **Share sheet** — Copy URI / Copy AndVPN JSON / Copy v2ray json accurately by protocol.
- **OpenVPN** — bundled engine path (no Homebrew); better logs and TUN discovery.

### Also

- Auto update marquee (launch / periodic / resume) when a newer release is available.
- CI: unsigned Mac DMG pack no longer fails on Intel when Finder cannot see a `-nobrowse` volume (−1728 / hdiutil 16).
- Carries 0.1.31 updater feed UX + OS-specific privileges copy.

### Install

- **Windows:** `AndVPN_0.1.34_x64-setup.exe`
- **macOS:** open the DMG → **Install AndVPN** (not AndVPN.app from the disk image) → `/Applications/AndVPN.app`
  - Then Spotlight: **Cmd+Space** → type `AndVPN`
- **Linux:** `AndVPN_0.1.34_x64.deb` or AppImage

### Maintainers

Apple notarization + Azure Trusted Signing remain **optional**. Updater minisign key required. See `docs/CODE_SIGNING.md`.
