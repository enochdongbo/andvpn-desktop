# Changelog

## 0.1.48

- **Arabic** — with right-to-left screens, next to English, French and Chinese; the tray menu and the Windows installer follow too. Translations are machine drafts.

## 0.1.47

- **Plain words** — developer notes are gone from Settings, Servers and the install screen; the Windows helper section shows only on Windows.

## Unreleased

- **IKEv2 on Mac and Linux (not proven)** — sign in with your profile's username and password; the server must show a trusted certificate for its name. Nothing to install in the system's settings. Carries IPv4; IPv6 is blocked while connected.
- **SoftEther on Mac and Linux (not proven)** — sign in to the SoftEther server with your profile, through its SSTP mode, with a bundled helper. The server's certificate is checked. Carries IPv4; IPv6 is blocked while connected.
- **WireGuard Plus on Mac and Linux (not proven)** — the disguised WireGuard (AmneziaWG) in your profile can now be chosen and connected; it counts as connected only after the server answers. Not on Windows yet.
- **Real version in reports** — the app always told the server it was 0.1.7; it now sends its actual version and system.
- **Data totals** — each heartbeat carries bytes received and sent, so the session monitor can show them.
- **Sessions recover after sleep** — if the site closed a quiet session while the tunnel is still up, the app opens a new one; if the site ended it on purpose, the app stops reporting.
- **OpenVPN tells the truth (Mac, Linux)** — it is "connected" only when OpenVPN says it is ready. After 45 seconds without that, the app stops it and explains, where it used to show Connected.
- **WireGuard on Mac** — the release bundles `bash` 5 and `wireguard-go`, without which `wg-quick` could not start.
- **Only `.andvpn` files are ours** — the app no longer puts its icon on, or opens by default, `.ovpn`, `.conf`, `.json` and `.txt` files. `.ovpn` and `.conf` list AndVPN under "Open with", and everything can still be imported inside the app. Updating on Windows gives the old file types back.
- **Honest labels** — OpenConnect, IKEv2 and SoftEther show Planned until the server can serve them.

## 0.1.46

- **Data usage** — received and sent data for each profile by day, week, month and all time, with a chart. Kept on this computer across restarts and updates.
- **Counting on Mac and Linux** — data is now counted for full-tunnel connections of every type, not only V2Ray.

## 0.1.45

- **Security: imported profiles cannot run commands** — a `.ovpn` or `.conf` with lines such as `up`, `plugin` or `PostUp` is refused, and OpenVPN runs with `--script-security 1`.
- **Security: Windows helper** — a random password, and it runs only the tunnel engines and Windows PowerShell.

## 0.1.44

- **Desktop config import fix** — native `.andvpn` files open and import directly, while fallback `.conf`, `.ovpn`, `.json`, and `.txt` files require an explicit format choice.
- **Mac/Windows open-event hardening** — launch file paths and macOS Opened URLs feed the same importer, with startup queuing and visible read errors.
- **Cross-platform build fix** — replaced the Windows Rust iterator mismatch in launch-file argument parsing and retained focused parser tests.

## 0.1.36

- **macOS window drag** — Overlay titlebar no longer leaves an empty non-draggable top padding. Adds a real drag strip + `data-tauri-drag-region` on Connect/Profiles/Servers/Settings chrome, and `core:window:allow-start-dragging`. Header buttons/inputs stay `no-drag` / without the attribute so they remain clickable. Light-mode tokens from 0.1.35 unchanged.

## 0.1.35

- **Light mode surfaces** — semantic theme tokens drive panels, chrome, insets, sheets, hairlines, and soft accent text so Connect/Profiles/Servers/Settings (protocol/server chips, data usage, bottom nav, subscription footer) use white/soft-gray surfaces with readable dark text instead of leftover navy slabs. Dark mode keeps prior slate look.

## 0.1.34

- **Mac DMG pack CI (fix)** — skip Finder icon layout entirely under CI (`-nobrowse` mounts are invisible to Finder → −1728; probing Finder left Intel `hdiutil detach` at exit 16). Unique RW volume name, attach/detach retries, restore user-facing `AndVPN` label via `diskutil rename`.
- Carries 0.1.32/0.1.33 product work (auto-update marquee, `.andvpn` icon, menu bar, Spotlight, Mac traffic, share labels, OpenVPN bundle).

## 0.1.33

- Partial DMG pack harden (non-fatal Finder AppleScript + detach retries). Still invoked Finder under CI; superseded by 0.1.34.

## 0.1.32

- **Auto update marquee** — background check on launch, every 3h, and on window resume (throttled). Settings → Check for updates stays; both paths share the same-version guard. Marquee appears without visiting Settings when remote is strictly newer.
- **Mac `.andvpn` Finder icon** — `AndVPNDocIcon.icns` + UTI `com.ekddigital.andvpn.config` (aligned with andvpn-ios-macos); CI verifies Resources + Info.plist on arm64/x64 DMGs.
- **Menu bar status item** — Connect / Disconnect / Show / Quit near battery/Wi‑Fi (tray on Win/Linux).
- **Spotlight** — Install AndVPN runs `lsregister` + `mdimport` after copy to `/Applications`; CFBundleName/DisplayName = AndVPN.
- **Live traffic on Mac** — Darwin `netstat -ibn` adapter stats + WireGuard `wg show transfer`; Unix V2Ray wires Xray Stats API so Connect shows RX/TX like Windows.
- **Share labels** — Copy URI plus protocol-accurate Copy v2ray json / Copy AndVPN JSON / OpenVPN / WireGuard (no mislabeled “vray json”).
- **OpenVPN Mac** — bundled binary via `@executable_path/lib`, chmod, `--mute 0`, utun parse for traffic, last-failure logs; no Homebrew required.
- Carries 0.1.31 updater feed UX + privileges copy + Latest-after-assets.

## 0.1.31

- **Updater feed UX** — manual Check for updates maps missing/`latest.json` failures to a clear “still publishing” message (empty Latest tag broke Mac checks while 0.1.30 assets were uploading).
- **Privileges copy** — platform-specific Settings text so macOS/Linux do not lead with Windows Helper wording.
- **Release CI** — `make_latest: true` on softprops publish so Latest flips only with uploaded installers + `latest.json`.
- Carries 0.1.30 Mac bottom-nav stretch fix + Overlay chrome polish.

## 0.1.30

- **Mac bottom nav fix** — Overlay-era 3-row `auto 1fr auto` grid (0.1.27+) assigned `1fr` to the tab bar whenever the update marquee/notices were absent, stretching active tabs into tall “pillars” and mis-centering labels on tab switch (still in 0.1.28 / 0.1.29). Shell is now a column flex with a stable `.app-main`; nav stays compact and evenly centered.
- **Mac chrome polish** — taller Overlay traffic-light clearance; brand/section titles indented past lights; Settings hub row box-sizing; nav appearance/focus reset.
- Carries 0.1.29 AND proto badge + bundled WireGuard/OpenVPN/Xray and Node 24 Actions bumps (`checkout@v7` / `setup-node@v7`).

## 0.1.29

- **Profiles proto strip** — badge shows **AND** (AndVPN brand) instead of **V2**; label centered in the strip (flex outer + rotated inner).
- **Self-contained WireGuard + OpenVPN + Xray** — release CI bundles all three per OS/ABI; Unix WireGuard uses `engines::ensure_wireguard()` (no brew/apt “install wireguard-tools first”).
- SoftEther/OpenConnect errors no longer tell users to install a third-party GUI first; prefer Ready bundled protocols.
- Includes CI Node 24 Actions bump (`207c744`).
- Carries 0.1.28 OpenVPN/Xray self-contained path + Install AndVPN DMG flow.

## 0.1.28

- **Self-contained OpenVPN + Xray** — macOS/Windows/Linux release builds bundle OpenVPN and Xray inside the app (no Homebrew/apt “install OpenVPN first”). Unix connect uses `engines::ensure_openvpn()` (bundle → app-data download → PATH).
- **Mac “openvpn not found” fix** — removed the apt/brew hard-fail that blocked Connect while the protocol chip showed OpenVPN READY.
- Prefer **V2Ray** when the profile includes it (unchanged); OpenVPN works from the bundled binary when selected.
- Engine sidecars (`engine-openvpn-*.tar.gz`) published with the release for first-connect fallback.
- Carries Language/Appearance, update marquee, Mac chrome, Share sheet from 0.1.25–0.1.27.

## 0.1.27

- **Settings IA** — separate **Language** (en/zh/fr) and **Appearance** (system/dark/light theme); Appearance is no longer a language alias.
- **Update marquee** — thin scrolling top strip when a *newer* update is available (same-version guard kept); tap starts update / restart; dismissible.
- **macOS chrome** — Overlay title bar + traffic-light padding; header SVG stroke colors fixed for WebKit; `.andvpn` Editor association + Info.plist document type (reinstall/Launch Services may be needed for Finder icon).
- Carries Share sheet polish from 0.1.25–0.1.26.

## 0.1.26

- **Share sheet polish** — match V2Box confirmed UX: curved row Share icon, circular close, **Copy Uri Code** + **Copy v2ray json** labels (en/zh/fr), QR + optional Export `.andvpn`.
- Carries 0.1.25 Profile Share.

## 0.1.25

- **Profile Share** — V2Box-style Share action on each Profiles row opens a compact sheet with QR, Copy URI, Copy JSON, and Export `.andvpn` (desktop). Uses protocol share links when the stored blob is already a URI; otherwise encodes a full `andvpn://` deep link.
- Carries 0.1.24 compact Profiles denser rows + Ping All / Sort by.

## 0.1.24

- **Profiles denser V2Box rows** — ping pill sits in-row beside host (not in the action rail); Sort by Default/Name/Ping + Ping All toolbar; thinner rows; host:port primary meta line.
- Carries 0.1.23 same-version updater guard.

## 0.1.23

- **Updater same-version guard** — after `check()`, compare remote vs installed (`APP_VERSION` + plugin `currentVersion`); equal or older clears “Update available” and does not start Install/download. Fixes Mac loop offering v0.1.21 again when already on v0.1.21.
- Carries 0.1.22 compact Profiles rows, rename-while-connected guard, single-line expiry.

## 0.1.22

- **Compact Profiles** — V2Box-style dense rows (proto strip, host, ping badge, rename/remove) with AndVPN branding.
- **Ping** — real TCP node latency per profile; when connected, HTTP probe to the Settings speed-test host (never fakes success). Ping All respects concurrency.
- **Rename** — edit profile display names; blocked (with reason) while that profile is the connected one.
- **Expiry copy** — single “No expiry” line (no redundant lifetime / no-expiration-date pair).
- Carries 0.1.21 Settings hub + OS locale detect, and 0.1.20 Mac **Install AndVPN** unsigned DMG path.

## 0.1.21

- **Settings hub** — V2Box-style hub with focused network/app sub-pages and back navigation (was missing from the v0.1.20 tag).
- **OS locale detect** — pick UI language from `navigator` language tags on first run when `andvpn.locale` is unset; Settings Appearance overrides stay sticky.
- Carries 0.1.20 Mac **Install AndVPN** unsigned DMG path (open Install AndVPN from the DMG, not AndVPN.app first).

## 0.1.20

- **macOS Install AndVPN (unsigned interim)** — unsigned DMGs embed a branded **Install AndVPN** app that copies AndVPN to Applications, clears quarantine on that install *before* launch, then opens AndVPN. Fixes Gatekeeper “damaged / Move to Trash” when users opened AndVPN.app from the DMG (in-app sheet never ran).
- Keeps `INTERIM_UNSIGNED_INSTALL` + in-app **Continue anyway**; soft-skip Apple secrets unchanged.
- Docs / release notes: Mac users open **Install AndVPN** from the DMG first until notarized.

## 0.1.19

- **In-app allow-install (unsigned interim)** — first launch clears quarantine / MOTW / +exec in the background and shows AndVPN **Continue anyway** (optional Open system settings). No separate helper scripts for users.
- **CI optional signing** — Apple notarization and Azure Trusted Signing soft-skip when secrets are missing; updater minisign key still required. Flip `INTERIM_UNSIGNED_INSTALL` in `install_allow.rs` when paid signing is live.
- **Windows NSIS** — post-install Unblock-File hook on installed binaries.
- Carries 0.1.18 product work: V2Box-inspired Settings, V2Ray connect merge, V2Ray-first Connect.

## 0.1.18

- **V2Box-inspired Settings** — tunnel, DNS, routing, and geo controls in AndVPN chrome (sectioned hub; prefs persist across launches).
- **V2Ray connect merge** — safe DNS object + routing domain strategy / managed rules prepend into Xray config on connect when enabled (does not strip imported full-JSON routing unless the user opts into AndVPN-managed rules).
- **macOS notarization CI** — Developer ID + `notarytool` + staple when secrets exist (hard-fail softened in 0.1.19).
- **First-run protocol** — prefer **V2Ray** when the profile includes it so Connect works without admin tools / filtered-Wi‑Fi OpenVPN traps.
- **Install docs** — double-click paths for Win/mac/Linux (`.deb` preferred on Ubuntu).
- **Follow-ups (not in this release)** — Windows WFP kill-switch / route enforce, geo.dat download I/O, subscription HTTP fetch wiring, and speed-test probe runner.

## 0.1.17

- **OpenVPN usable-tunnel gate (Windows)** — do not claim Connected on the first ready marker; require an 8s post-ready stability window. Soft-reset / connection-reset flaps abort with honest failure copy and one-click **V2Ray** fallback (avoids Connected + black-hole `redirect-gateway` routes).
- **Prefer reachable public TCP `9443`** — when the OpenVPN host accepts TCP `9443`, use it first and do **not** exclusive-bind a localhost SSH forward (flaky forwards were marking Connected while Google/ChatGPT timed out). Local forward remains for blocked nets only.
- **SSH assist** — skip starting/using TCP-over-SSH when direct OpenVPN TCP is already reachable.

## 0.1.16

- **OpenVPN readiness on muted logs** — CLI `--mute 0` plus PUSH_REPLY/route success markers so Connected is detected when profile `mute 20` hides Initialization Sequence Completed.
- **OpenVPN TCP-forward proto** — when localhost forward is live, force `proto tcp` and prefer `127.0.0.1` first.
- **OpenVPN security model (Windows)** — production path remains profile remotes + TCP `9443` (never nginx `:443`); reuse an already-listening localhost forward when present. Optional TCP-over-SSH assist is **off by default**, requires explicit `enabled` + `sshHost` in `%LOCALAPPDATA%\AndVPN\openvpn-ssh-fallback.json` (or env), validates host/IP, binds localhost only, never hardcodes personal jump hosts or keys, and never auto-discovers `~/.ssh/config`. Networks that block OpenVPN should use **V2Ray**.

## 0.1.15

- **Production macOS + Linux tunnels** — WireGuard, OpenVPN, OpenConnect, and V2Ray connect/disconnect for real (no preview gates). macOS elevates once via `osascript`; Linux via `pkexec` (never interactive `sudo`).
- **Shared Xray config prep** — macOS/Linux accept full JSON plus `vmess://` / `vless://` using the same path as Windows; Xray downloads into app data on first connect.
- **Release notes / README** — remove macOS/Linux “preview-only” language; document residual admin / Gatekeeper / planned IKEv2+SoftEther limits honestly.
- **CI** — production labeling for Win x64, macOS x64+arm64, Linux AppImage+deb release jobs.

## 0.1.14

- **OpenVPN profile-first remotes** — keep authored `.ovpn` remotes in standalone OpenVPN Connect order instead of forcing speculative TCP `9443` first; append `9443` only as a last-resort fallback and never inject nginx `:443`.
- **Local TCP-forward detection** — when a localhost OpenVPN forward is listening (e.g. `127.0.0.1:19443`), prepend it automatically so SSH-tunneled profiles work like the native client.
- **OpenVPN failure diagnostics** — persist `%LOCALAPPDATA%\AndVPN\OpenVPN\last-failure.log` / `.ovpn` and surface clearer UDP-vs-TCP timeout copy.
- **Release packaging** — macOS updater `.app.tar.gz` bundles are produced in CI so multi-platform GitHub Releases can publish Windows + macOS + Linux assets.

## 0.1.13

- **Traffic clarity** — hides packet counts when a protocol cannot report them while preserving supported packet metrics and byte totals.
- **Connect and profile polish** — removes the public OS-tunnel banner, adds breathing room around Connect, aligns the profile pill with header actions, and clarifies device-local profile removal.
- **V2Ray-first exports** — generated multi-protocol configs and manifests select V2Ray when available and retain the existing preference when it is not.
- **Cross-platform downloads** — the release pipeline publishes Windows stable builds plus macOS and Linux preview installers, with platform-specific signed updater bundles and explicit preview limitations.

## 0.1.12

- **Compact cross-protocol traffic view** — shows received/sent session totals, local-day totals, live rates, and packet totals where supported; hides noisy backend details and avoids exposing API response bodies.
- **Connect and profile polish** — removes the public OS-tunnel banner, hides unsupported packet counts instead of showing dashes, adds breathing room around the Connect control, aligns the profile pill with the header actions, and clarifies that removing a profile only removes it from this device.
- **Protocol picker order** — V2Ray, OpenVPN, then WireGuard.
- **Subscription card layout** — aligns the status and profile name on one row with the expiry/lifetime detail centered below; adds Tailwind CSS/PostCSS tooling and shared theme tokens.
- **Pin window** — adds a desktop title-area control to keep the app above other windows.
- **V2Ray defaults and traffic** — starts new profiles on V2Ray and correctly reads Xray traffic counters when unused outbounds omit values.
- **Languages and About** — adds French alongside English and Chinese, and identifies EKD Digital as the app developer with a link to its website.

## 0.1.11

- **V2Ray Windows System Proxy & Bundled Xray** — connecting V2Ray now bundles `xray.exe` in Windows releases (no runtime GitHub download needed behind restricted networks), configures Xray cleanly (supporting `vmess://`, `vless://`, and full Xray JSON with SNI, `http/1.1` ALPN for WebSocket+TLS, automatic HTTP inbound injection, dynamic free ports, and private CIDR direct bypass rules), verifies tunnel reachability before enabling WinINET (`HKCU\...\Internet Settings`) + `InternetSetOptionW` refresh (zero PowerShell/console flashes), and **always snapshots and restores** original proxy settings on disconnect, cancel, failure, quit, or crash recovery.
- **OpenVPN Root-Cause Fixes** — stopped blindly injecting non-OpenVPN port `443` (nginx V2Ray WSS) into `.ovpn` profiles, preserved `127.0.0.1`/`localhost` SSH-tunneled profiles, preferred native `ovpn-dco` first with automatic `--disable-dco` fallback on DCO driver failure (eliminating TAP DHCP stalls after `PUSH_REPLY`), and fixed `summarize_timeout()` so `PUSH_REPLY`/adapter stalls are diagnosed accurately instead of misreporting network blocking.
- **One-Click V2Ray Fallback** — when a direct tunnel (e.g. OpenVPN) fails due to network/protocol blocking and V2Ray is configured in the active profile, the Connect card offers a one-click **Switch to V2Ray & Connect** action.
- **Traffic Poller Hygiene** — prevented V2Ray from falling back to fuzzy NIC matching in `GetIfTable2` (avoiding counters from unrelated adapters).

## 0.1.10

- **Fix `AndVPN (Not Responding)` UI freeze (P0)** — converted all `#[tauri::command]` handlers (`vpn_connect`, `vpn_disconnect`, `vpn_status`, `vpn_list_servers`, `vpn_import_config`, `vpn_helper_*`, profile commands) to `async fn` and moved blocking I/O, helper IPC, and connect waits onto `tauri::async_runtime::spawn_blocking` so nothing ever blocks the main UI thread.
- **Instant cancel on Disconnect while Connecting** — `VpnManager` tracks per-attempt `Arc<AtomicBool>` cancel flags and never holds its state `Mutex` across I/O or waits. Clicking **Disconnect** while Connecting signals the backend/helper immediately (200ms poll cadence), terminates any in-flight OpenVPN/WireGuard startup, and transitions back to Disconnected without waiting 60s+.
- **OpenVPN & Helper IPC hardening** — tightened OpenVPN connect budget to 60s (covering all 4 TCP/UDP remotes cleanly), added fast connect/read timeouts on helper health pings, and prevented stale connect results from overwriting Disconnected UI state.
- **Tests** — added Rust concurrency tests verifying `status()` returns in <100ms during slow connects, `disconnect()` cancels in-flight connects promptly, and all `#[tauri::command]` handlers remain `async fn`.

## 0.1.9

- **Fix Terminal flash loop (P0)** — Connected-state traffic polling no longer shells `powershell` / `cmd` / visible consoles for **any** protocol (WireGuard, OpenVPN, V2Ray, IKEv2, SoftEther, OpenConnect). Adapter counters use Win32 `GetIfTable2`; WireGuard `wg.exe` (if used) runs with `CREATE_NO_WINDOW`. OpenVPN connect wait uses native `OpenProcess` instead of flashing `tasklist`.
- Shared `win_process::silent_command` / `CREATE_NO_WINDOW` on remaining one-shot engine/cleanup spawns.
- Regression tests assert the traffic hot path never invokes powershell/cmd and that silent spawn helpers are wired.

## 0.1.8

- **Fix open/close flicker (P0)** — elevated AndVPN Helper no longer shares the GUI launch path. Helper runs as `%LOCALAPPDATA%\AndVPN\andvpn-helper.exe` (headless by executable name even if UAC drops argv). `--andvpn-helper` is still detected before any Tauri/single-instance/window setup; single-instance ignores helper argv so Connect retries cannot thrash focus.
- **OpenVPN reliability** — prefer `remote <host> 9443 tcp-client` first (then profile remotes, then 443 TCP); pass `--disable-dco` plus short connect/server-poll timeouts so blocked UDP fails over inside 90s; wait for `Initialization Sequence Completed`; surface short AndVPN errors instead of raw OpenVPN spam.
- **Hygiene** — failed Connect / Disconnect sweeps AndVPN Desktop orphans only (never the Desktop\AndVPN SSH+OpenVPN strip).

## 0.1.7

- **AndVPN Helper (Windows)** — one AndVPN-branded elevation installs a privileged helper that owns WireGuard/OpenVPN/Xray process control over localhost IPC. Connect/Disconnect no longer runs `Start-Process -Verb RunAs` on `wireguard.exe` / `openvpn.exe` / PowerShell, so Windows never asks to “open WireGuard” or “allow OpenVPN” per connect.
- **Bundled engines** — prefer AndVPN app-data / bundled copies; official GUI apps are never required. Child processes use `CREATE_NO_WINDOW` (no terminal flash).
- **Sanitized Connect errors** — PowerShell stack traces, Program Files paths, and product-branded UAC cancel text collapse to short EN+zh AndVPN Helper copy.
- **Settings → AndVPN Helper** — status Running / Needs permission / Unavailable, plus **Grant permission** for the one-time AndVPN UAC.

## 0.1.6

- **Camera / QR** — WebView2 no longer shows `http://tauri.localhost` for camera permission. AndVPN auto-grants camera in Rust and shows a branded AndVPN consent screen before starting the webcam. Clearer EN+zh errors (denied / in-use / missing); **Upload a QR image** remains the solid fallback.
- **Engine independence** — WireGuard / OpenVPN / Xray resolve **bundled → app-data sidecars → system PATH**. Missing engines can download into app data on first connect so users do not need a pre-installed client. Base NSIS stays lean (~8–25 MB per engine when fetched). Copy no longer tells users to “install WireGuard first” when AndVPN can provide it.
- **Live traffic** — Connected screen shows Duration plus live ↓/↑ rates and session Received/Sent totals (WireGuard `wg` transfer / adapter stats; other backends via adapter heuristics). Compact strip above the subscription card — no scrollbar at the default window size.
- **Tunnel hygiene** — Disconnect fully tears down the engine; app quit / Exit sweeps AndVPN Desktop orphans (`andvpn-wg-*` services, Temp\AndVPN session processes, AndVPN-IKEv2 RAS). Never touches the intentional `Desktop\AndVPN` / `andvpn-fix` SSH+OpenVPN strip. Smoke tests default to non-live; live smokes always disconnect in finally-style blocks.
- i18n: EN + zh-CN parity for new QR consent, traffic, and engine settings copy.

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
