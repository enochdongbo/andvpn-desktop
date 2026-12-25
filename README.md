# AndVPN Desktop

![Screenshot of pc](docs/screenshot.webp)

Cross-platform **meta-protocol** VPN client (**Tauri v2 + Rust + Vue 3**).

AndVPN is **not** a VPN protocol — it orchestrates system / app-data engines from one `.andvpn` config + session API (`https://vpn.andgroupco.com`).

**Production on Windows, macOS, and Linux.** Installers for all three ship on every release tag.

## Download

**https://github.com/enochdongbo/andvpn-desktop/releases**

| Platform | Assets |
|---|---|
| Windows x64 | `AndVPN_<version>_x64-setup.exe` |
| macOS Intel / Apple Silicon | `AndVPN_<version>_x64.dmg`, `AndVPN_<version>_arm64.dmg` |
| Linux x64 | `AndVPN_<version>_x64.AppImage`, `AndVPN_<version>_x64.deb` |

**First-time users:** download the installer for your OS → follow the platform steps below (Mac: **Install AndVPN** from the DMG until notarized) → **Continue anyway** / Open Anyway / Run anyway if the OS warns → import your `.andvpn` → Connect (defaults to **V2Ray** when available).

Signing details for maintainers: [`docs/CODE_SIGNING.md`](docs/CODE_SIGNING.md). Apple notarization and Azure Trusted Signing are **optional** in CI for now; interim install permission lives in the DMG Installer + in-app sheet. Paid signing comes later.

### End-user install (Windows)

1. Download `AndVPN_<version>_x64-setup.exe` from the latest release.
2. Double-click the installer. If SmartScreen appears: **More info → Run anyway**.
3. Open AndVPN → tap **Continue anyway** if shown → import your **`.andvpn`** → **Connect**.
4. Windows may ask **once** to allow **AndVPN** (AndVPN Helper).

### End-user install (macOS)

1. Download the DMG for your Mac (`arm64` for Apple Silicon, `x64` for Intel).
2. Open the DMG → double-click **Install AndVPN** (until Apple notarization is live — do not open AndVPN.app directly from the disk image).
3. Install AndVPN places the app in Applications, clears download quarantine there, and launches AndVPN. Tap **Continue anyway** if shown.
4. If Install AndVPN is blocked once: **Privacy & Security → Open Anyway**, then run Install AndVPN again.
5. Import your **`.andvpn`** → **Connect**. Defaults to **V2Ray** when the profile includes it (bundled Xray — no Homebrew). **OpenVPN** and **WireGuard** use bundled engines (no separate client install). OpenConnect may still need a system binary + one admin approval; SoftEther and IKEv2 are bundled but not yet proven.

### End-user install (Linux)

1. **Ubuntu / Debian (preferred):** download `AndVPN_<version>_x64.deb` → double-click (or open with Software Install).
2. **Other distros:** download the AppImage → open it (AndVPN marks executable on first launch when needed).
3. Import your **`.andvpn`** → **Connect**. V2Ray needs no extra packages; other protocols may prompt via **pkexec** once.

CI builds installers on `v*` tags (or `workflow_dispatch` with a matching tag).

## Protocol matrix (honest)

| Protocol | Windows | macOS | Linux |
|---|---|---|---|
| **WIREGUARD** | **Ready** (bundled) | **Ready** (bundled + admin) | **Ready** (bundled + pkexec) |
| **AMNEZIAWG** (WireGuard Plus) | Not yet | Not proven (bundled + admin) | Not proven (bundled + pkexec) |
| **OPENVPN** | **Ready** (bundled) | **Ready** (bundled + admin) | **Ready** (bundled + pkexec) |
| **V2RAY** | **Ready** (bundled Xray) | **Ready** (bundled Xray) | **Ready** (bundled Xray) |
| **OPENCONNECT** | **Ready** | **Ready** (admin) | **Ready** (pkexec) |
| **IPSEC / IKEv2** | **Ready** | Not proven (bundled + admin) | Not proven (bundled + pkexec) |
| **SOFTETHER** | **Ready** | Not proven (bundled + admin) | Not proven (bundled + pkexec) |

On Connect, open the **Protocol** chip (chevron) to pick any protocol present in your `.andvpn`.

## Residual OS limits

- macOS / Linux WireGuard, OpenVPN, and OpenConnect need a **one-time admin** approval (osascript / pkexec) or root; **V2Ray** does not.
- macOS / Linux SoftEther (through the server's SSTP mode, which must be on) and IKEv2 use a bundled helper (`helpers/tunnel`). It checks the server's certificate, carries IPv4 only and blocks IPv6 while connected. IKEv2 needs nothing installed in macOS settings.
- V2Ray applies a best-effort system HTTP proxy; some desktop environments may need manual proxy settings.
- **OpenVPN on filtered Wi‑Fi** — AndVPN tries profile UDP remotes, then TCP `9443`. If both are blocked, use **V2Ray** (default / one-click fallback). Optional TCP-over-SSH is advanced and **disabled by default**.

## Data usage

The Connect screen shows received and sent data for the current connection and
the current local day. Rates update while connected; packet counts appear when
the active tunnel exposes them. Daily byte totals are stored locally in
`traffic-totals.json` under AndVPN app data and reset at local midnight. They
are not sent to the session API.

Windows tunnel protocols use their own adapter counters. V2Ray uses Xray's
StatsService over a loopback-only API listener, so its totals do not include
unrelated computer traffic. Packet counts are not exposed by WireGuard's
transfer command or Xray's StatsService and are shown as unavailable there.

## Profiles, expiry, privacy

- **Multiple profiles** — every imported `.andvpn` is saved (`profiles.json` in the app data dir) and never overwrites another.
- **Subscription card** — days remaining + expiration date, or a centered **No expiry / Lifetime** state.
- **Import** — file, paste / `andvpn://`, webcam QR scan, or QR **image** upload.
- **Single instance** — a second launch focuses the running window; a double-clicked `.andvpn` is imported there.
- **Privacy Policy** — `https://vpn.andgroupco.com/privacy`.

## Demo list vs live API

Without an imported config, **Locations** shows a **demo placeholder** list (Singapore / US East / Frankfurt). Real servers, endpoints, and protocol blobs come from your imported `.andvpn` (v1) or API-hydrated v2 manifest. Session start / heartbeat / end hit the live API at `vpn.andgroupco.com`.

## Size strategy (self-contained engines)

- Base app = **orchestrator** (Tauri + Vue + Rust session/import/status/traffic).
- Release CI **bundles OpenVPN + Xray** into the installer/DMG so users never install a separate VPN client.
- Resolution: **bundle resources → app-data `engines/` → system PATH** (+ first-connect sidecar download if stripped).
- Release profile uses `lto`, `strip`, `codegen-units=1`, `panic=abort`.

## Dev

```bash
cd web/andvpn/andvpn-desktop
npm install
npm run start:vite   # UI only
npm run start        # Tauri (native helpers)
npm run typecheck
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml --lib
```

### App version

`src-tauri/Cargo.toml` is the canonical version source. To bump:

```bash
npm run version:set -- 0.1.15
```

If Cargo.toml was edited directly, synchronize with `npm run version:sync`. `npm run version:check` detects drift.

The UI uses Tailwind CSS app-wide through PostCSS. Shared colors and fonts are
defined in `tailwind.config.js`.

Local Windows installer (same shape as CI):

```bash
npm run tauri -- build --target x86_64-pc-windows-msvc --bundles nsis
```

## Git identity

Owner: `enochdongbo`. Before commit/push: `gsu enochdongbo`. Never stage `.env` or private keys.
