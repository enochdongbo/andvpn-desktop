# Changelog

## 0.1.5

- **In-app auto-update** (`tauri-plugin-updater` + `tauri-plugin-process`) — AndVPN checks GitHub Releases shortly after startup (silent, non-blocking, no error popups) and from **Settings → Check for updates**, which also shows the current version and last-check status. When a release is found a card shows the new version and notes with **Update now** / **Later** ("Later" hides it for the session). Update now downloads with a real progress bar; then **Restart AndVPN** (app only — never the computer) applies it. A connected tunnel is disconnected cleanly first, with a warning on the card.
- **Signed releases** — CI builds minisign-signed updater artifacts and publishes `AndVPN_<version>_x64-setup.exe`, its `.sig`, `latest.json` and `SHA256SUMS.txt` on every tag. The updater only installs packages matching the embedded public key.
- **Connect screen fits without scrolling** at the default window size — the tall "import a config" banner is gone (a one-line hint replaces it) and the subscription card is now a slim single-row strip.
- **Quick actions in the header** — QR button (camera scan, with "upload a QR image" fallback) and **+** button (import file / paste config) beside the title; the profile switcher pill and Profiles tab keep multi-profile one tap away.
- **Disabled Connect button** with no profile is now a calm muted state (`not-allowed` cursor, no spinner / wait cursor); the progress cursor and pulse only appear while actually connecting.
- Fixed the paste-config placeholder failing to render (unescaped `{ … }` in the i18n message).
- i18n: all new copy in EN and zh-CN (parity + placeholder tests).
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
