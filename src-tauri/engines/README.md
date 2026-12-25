# Bundled engines (CI-populated)

Release workflows run `scripts/*/bundle-engines.*` and place binaries here:

- `openvpn/` — OpenVPN client (+ macOS `lib/` dylibs)
- `xray/` — Xray-core
- `wireguard/` — `wg`, `wg-quick`; on macOS and Linux also WireGuard Plus
  (`awg`, `awg-quick`, `amneziawg-go`, built by `scripts/build-amneziawg.sh`,
  licences in `wireguard/licenses/`)

- `softether/` — `andvpn-softether`, macOS and Linux only, built by
  `scripts/build-softether.sh` from `helpers/softether`

These directories are gitignored; never commit binaries.
