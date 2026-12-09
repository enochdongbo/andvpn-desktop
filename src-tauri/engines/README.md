# Bundled engines (CI-populated)

Release workflows run `scripts/*/bundle-engines.*` and place binaries here:

- `openvpn/` — OpenVPN client (+ macOS `lib/` dylibs)
- `xray/` — Xray-core
- `wireguard/` — optional

These directories are gitignored; never commit binaries.
