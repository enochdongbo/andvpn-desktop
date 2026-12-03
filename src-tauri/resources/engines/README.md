# Portable VPN engines (optional)

AndVPN keeps the NSIS installer lean. Engines are **not** shipped inside the
base setup EXE by default. They stay **internal** to AndVPN — users are never
asked to install or open the WireGuard / OpenVPN GUI apps.

## Lookup order

1. **Bundled here** — drop binaries under `wireguard/`, `openvpn/`, or `xray/`
   and enable Tauri `bundle.resources` if you want them in the install tree.
2. **App data** — `%LOCALAPPDATA%\…\AndVPN\engines\<name>\` (or the Tauri app
   data `engines\` folder). First-connect download lands here.
3. **System PATH** — last resort only; AndVPN Helper still owns elevation so
   Windows never shows a WireGuard/OpenVPN-branded UAC.

## Elevation

Windows needs admin once to create a real TUN. AndVPN shows a **single
AndVPN-branded** consent (AndVPN Helper). After that, Connect/Disconnect is IPC
to the helper — no PowerShell windows, no per-protocol product UAC.

## Approximate download sizes (amd64)

| Engine | Typical size | Source |
|---|---|---|
| WireGuard tools | ~8–12 MB | Official Windows MSI (msiexec extract into AndVPN app data) |
| OpenVPN Community | ~5 MB | Official MSI extract (not OpenVPN Connect) |
| Xray-core | ~15–25 MB | GitHub release zip |
