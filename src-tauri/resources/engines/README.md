# Portable VPN engines

Release CI populates `src-tauri/engines/{openvpn,xray,wireguard}/` before
packaging so installers/DMGs are **self-contained**. Users must **not** install
OpenVPN, WireGuard GUI, or Xray separately for Ready protocols.

Scripts:

- `scripts/windows/bundle-engines.ps1`
- `scripts/macos/bundle-engines.sh`
- `scripts/linux/bundle-engines.sh`

## Lookup order

1. **Bundled** — `engines/openvpn`, `engines/xray`, `engines/wireguard` inside the app resources
2. **App data** — first-connect sidecar download if a binary was stripped/missing
3. **System PATH** — last resort only

## Elevation

Windows needs admin once (AndVPN Helper). macOS may prompt once via osascript
for OpenVPN/WireGuard/OpenConnect. V2Ray/Xray stays user-local (no admin).
