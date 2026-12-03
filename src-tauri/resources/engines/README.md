# Portable VPN engines (optional)

AndVPN keeps the NSIS installer lean. Engines are **not** shipped inside the
base setup EXE by default.

## Lookup order

1. **Bundled here** — drop binaries under `wireguard/`, `openvpn/`, or `xray/`
   and enable Tauri `bundle.resources` if you want them in the install tree.
2. **App data** — `%APPDATA%\com.ekddigital.andvpn.desktop\engines\<name>\`
   (first-connect download lands here).
3. **System PATH / Program Files** — existing WireGuard / OpenVPN / Xray installs.

## Approximate download sizes (amd64)

| Engine | Typical size | Source |
|---|---|---|
| WireGuard | ~8–12 MB | Official Windows MSI (msiexec extract) |
| OpenVPN Community | ~5 MB | Official MSI (not OpenVPN Connect) |
| Xray-core | ~15–25 MB | GitHub release zip |

First connect for a protocol may download into app data when nothing is found.
UAC is still required to install / tear down OS tunnels.
