#!/bin/bash
# Bundle Xray + OpenVPN + WireGuard tools into src-tauri/engines/ for Linux packages.
# Usage: bundle-engines.sh
# Requires: curl, unzip, apt, git, go, make, gcc.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
ENGINES="${ROOT}/src-tauri/engines"
XRAY_DST="${ENGINES}/xray"
OVPN_DST="${ENGINES}/openvpn"
WG_DST="${ENGINES}/wireguard"
TMP="${TMPDIR:-/tmp}/andvpn-bundle-engines-$$"
mkdir -p "$XRAY_DST" "$OVPN_DST" "$WG_DST" "$TMP"
cleanup() { rm -rf "$TMP"; }
trap cleanup EXIT

XRAY_VER="v25.3.6"
XRAY_ZIP="Xray-linux-64.zip"
echo "== Bundling Xray (linux-64) =="
curl -fsSL "https://github.com/XTLS/Xray-core/releases/download/${XRAY_VER}/${XRAY_ZIP}" -o "${TMP}/xray.zip"
unzip -o "${TMP}/xray.zip" -d "${TMP}/xray-extract" >/dev/null
XRAY_BIN="$(find "${TMP}/xray-extract" -type f -name xray | head -n1)"
if [ -z "$XRAY_BIN" ]; then
  echo "error: xray binary missing from ${XRAY_ZIP}" >&2
  exit 1
fi
cp "$XRAY_BIN" "${XRAY_DST}/xray"
chmod 755 "${XRAY_DST}/xray"
echo "Bundled ${XRAY_DST}/xray"

echo "== Bundling OpenVPN (apt package extract) =="
cd "$TMP"
apt-get download openvpn >/dev/null
DEB="$(ls -1 openvpn_*.deb | head -n1)"
dpkg-deb -x "$DEB" "${TMP}/ovpn-root"
OVPN_BIN="$(find "${TMP}/ovpn-root" -type f -name openvpn | head -n1)"
if [ -z "$OVPN_BIN" ]; then
  echo "error: openvpn binary missing from ${DEB}" >&2
  exit 1
fi
cp "$OVPN_BIN" "${OVPN_DST}/openvpn"
chmod 755 "${OVPN_DST}/openvpn"
# Linux openvpn typically links system libssl/liblzo — present on desktop distros.
if ! ldd "${OVPN_DST}/openvpn" >/dev/null 2>&1; then
  echo "warning: ldd could not resolve openvpn deps (cross/CI quirk); continuing"
fi
echo "Bundled ${OVPN_DST}/openvpn"

echo "== Bundling WireGuard tools (apt package extract) =="
apt-get download wireguard-tools >/dev/null
WG_DEB="$(ls -1 wireguard-tools_*.deb | head -n1)"
dpkg-deb -x "$WG_DEB" "${TMP}/wg-root"
WG_BIN="$(find "${TMP}/wg-root" -type f -name wg | head -n1)"
WG_QUICK="$(find "${TMP}/wg-root" -type f -name wg-quick | head -n1)"
if [ -z "$WG_BIN" ] || [ -z "$WG_QUICK" ]; then
  echo "error: wg / wg-quick missing from ${WG_DEB}" >&2
  exit 1
fi
cp "$WG_BIN" "${WG_DST}/wg"
cp "$WG_QUICK" "${WG_DST}/wg-quick"
chmod 755 "${WG_DST}/wg" "${WG_DST}/wg-quick"
echo "Bundled ${WG_DST}/wg + wg-quick"

bash "${ROOT}/scripts/build-amneziawg.sh" "${WG_DST}"
bash "${ROOT}/scripts/build-tunnel-helper.sh" "${ENGINES}/tunnel"
echo "Done."
