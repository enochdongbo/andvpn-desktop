#!/bin/bash
# Bundle Xray (+ optional OpenVPN) into src-tauri/engines/ for Linux packages.
# Usage: bundle-engines.sh
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
ENGINES="${ROOT}/src-tauri/engines"
XRAY_DST="${ENGINES}/xray"
OVPN_DST="${ENGINES}/openvpn"
TMP="${TMPDIR:-/tmp}/andvpn-bundle-engines-$$"
mkdir -p "$XRAY_DST" "$OVPN_DST" "$TMP"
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
echo "Done."
