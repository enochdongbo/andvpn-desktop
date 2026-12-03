# Changelog

## 0.1.4

- **Single instance (`tauri-plugin-single-instance`)** — launching `AndVPN.exe` again never opens a second window; it restores, shows and focuses the existing one. A `.andvpn` file passed on the command line is imported in the running window. `.andvpn` is registered as a file association in the NSIS installer.
- **Subscription card** — expiration date and days remaining at the bottom of Connect (matches Android). No-expiry / lifetime profiles show a centered "No expiry · Lifetime access" state.
- **Privacy Policy** — `https://vpn.andgroupco.com/privacy` (same URL as Android/iOS) in Settings and the Connect footer, opened in the system browser via `tauri-plugin-opener`.
- **Import options stacked** — Import file, Scan QR (webcam), Upload QR image (no camera needed; `jsqr`, lazy-loaded) and Paste config / `andvpn://`.
- **Multi-profile** — imports are persisted to `profiles.json` in the app data dir and no longer overwrite each other. New **Profiles** tab: switch, remove, per-profile expiry and protocols. Switching updates protocols, servers and the subscription card; if connected the app asks to disconnect first (enforced in Rust too). Old single-profile storage is migrated automatically.
- Kept from 0.1.3: chevron `Protocol ▾` sheet, no duplicate "Ready to connect", branded shield icons + NSIS installer/uninstaller icons.
- i18n: all new copy in EN and zh-CN (key parity covered by a test).

## 0.1.3

- Obvious protocol picker and Authenticode CI hooks.
