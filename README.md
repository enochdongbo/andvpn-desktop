# AndVPN Desktop

Cross-platform **meta-protocol** VPN client (**Tauri v2 + Rust + Vue 3**).

AndVPN is **not** a VPN protocol — it orchestrates system engines from one `.andvpn` config + session API (`https://vpn.andgroupco.com`).

**This release path is Windows-first.** macOS / Linux installers and IKEv2 / V2Ray / SoftEther / OpenConnect live tunnels are **not** claimed ready.

## Download (Windows)

Installers are published on GitHub Releases (NSIS):

**https://github.com/enochdongbo/andvpn-desktop/releases**

Asset name (AskOrAct-style): `AndVPN_<version>_x64-setup.exe`  
Example: `AndVPN_0.1.4_x64-setup.exe`

Windows Authenticode signing is optional in CI (Azure Trusted Signing or org PFX). Without those secrets, SmartScreen shows **Publisher: Unknown** — see [`docs/CODE_SIGNING.md`](docs/CODE_SIGNING.md).

### End-user install

1. Download the `*-setup.exe` from the latest release.
2. Run the installer (Windows x64; WebView2 is usually already present).
3. From the AndVPN dashboard, download your multi-protocol **`.andvpn`** and import it in **Profiles** (file, paste / `andvpn://`, QR scan, or QR image upload).
4. Pick **WireGuard** / **OpenVPN** / **V2Ray** → Connect. Windows may ask **once** to allow **AndVPN** (AndVPN Helper) — never to open the WireGuard or OpenVPN apps, and never a PowerShell window.
5. Engines stay internal. AndVPN uses bundled / app-data copies first (optional first-connect download into app data). You do **not** need the official WireGuard or OpenVPN GUI installed.

CI builds the NSIS installer on `v*` tags (or `workflow_dispatch` with a matching tag). Pushing `v0.1.0` publishes the release when Actions succeeds.

## Protocol matrix (honest)

| Protocol | Windows now | Notes |
|---|---|---|
| **WIREGUARD** | **Ready** | AndVPN Helper + bundled/app-data engine (one AndVPN UAC) |
| **OPENVPN** | **Ready** | AndVPN Helper + bundled/app-data engine (one AndVPN UAC) |
| **IPSEC / IKEv2** | **Ready** | Windows RAS (`Add-VpnConnection` + `rasdial`) |
| **V2RAY** | **Ready** | Optional `xray.exe` / `v2ray.exe` |
| **SOFTETHER** | **Ready** | SoftEther Client `vpncmd.exe` |
| **OPENCONNECT** | **Ready** | Optional `openconnect.exe` |

On Connect, open the **Protocol** chip (chevron) to pick any of the six — same sheet pattern as Android / iOS / C# Windows.

macOS Network Extension companion and Linux process helpers exist; **no macOS Release asset yet**.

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

## Profiles, expiry, privacy (0.1.4)

- **Multiple profiles** — every imported `.andvpn` is saved (`profiles.json` in the app data dir) and never overwrites another. Switch or remove them in **Profiles**; switching while connected asks to disconnect first.
- **Subscription card** (bottom of Connect, like Android) — days remaining + expiration date, or a centered **No expiry / Lifetime** state.
- **Import** — file, paste / `andvpn://`, webcam QR scan, or QR **image** upload (`jsqr`, lazy-loaded).
- **Single instance** — a second launch focuses the running window; a double-clicked `.andvpn` is imported there.
- **Privacy Policy** — `https://vpn.andgroupco.com/privacy` (Settings + Connect footer), opened in the system browser.

## Demo list vs live API

Without an imported config, **Locations** shows a **demo placeholder** list (Singapore / US East / Frankfurt). Real servers, endpoints, and protocol blobs come from your imported `.andvpn` (v1) or API-hydrated v2 manifest. Session start / heartbeat / end hit the live API at `vpn.andgroupco.com`.

## Size strategy (lean installer)

- Base app = **orchestrator** (Tauri + Vue + Rust session/import/status/traffic).
- Engines are **not** embedded in the NSIS setup by default (keeps the installer small).
- Resolution: **bundle resources → `%APPDATA%\…\engines\` → system PATH**.
- Optional first-connect download into app data (honest size: WG ~8–12 MB, OpenVPN ~5 MB, Xray ~15–25 MB).
- Drop portable binaries under `src-tauri/resources/engines/` if you want them shipped in a custom build.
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

`src-tauri/Cargo.toml` is the canonical version source. To bump the app version
and update its package, Tauri, runtime, lockfile, and release-note metadata:

```bash
npm run version:set -- 0.1.14
```

If Cargo.toml was edited directly, synchronize the derived files with
`npm run version:sync`. `npm run version:check` detects drift; frontend and
Tauri builds and the release workflow run this check automatically.

The UI uses Tailwind CSS app-wide through PostCSS. Shared colors and fonts are
defined in `tailwind.config.js`; use Tailwind utilities for new or updated UI.
Existing semantic component styles remain in Tailwind's `components` layer to
preserve the current design as those screens are updated.

Local Windows installer (same shape as CI):

```bash
npm run tauri -- build --target x86_64-pc-windows-msvc --bundles nsis
# → src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/
```

### Quick test (Windows WireGuard)

1. Profiles → import multi-protocol `.andvpn` **or** a WG `.conf`.
2. Connect → approve **AndVPN** once if Windows asks for the network helper (first run may also download an AndVPN engine into app data).
3. Status shows the live tunnel (`stub: false`) with Duration, connection/day totals, and RX/TX rates.

### Quick test (Windows OpenVPN)

1. Import a complete `.ovpn` / multi-protocol `.andvpn` with an OPENVPN entry (or keep a Community install on PATH).
2. Select **OpenVPN** → Connect → approve the administrator prompt.
3. App waits up to ~90s for `Initialization Sequence Completed`, then status is live (`stub: false`).

## Git identity

Owner: `enochdongbo`. Before commit/push: `gsu enochdongbo`. Never stage `.env` or private keys.
