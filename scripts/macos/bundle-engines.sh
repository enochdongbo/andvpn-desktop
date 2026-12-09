#!/bin/bash
# Bundle Xray + relocatable OpenVPN into src-tauri/engines/ for the macOS DMG.
# Usage: bundle-engines.sh [arm64|x64]
# Requires: curl, unzip, brew (openvpn + dylibbundler).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
ARCH_IN="${1:-}"
if [ -z "$ARCH_IN" ]; then
  case "$(uname -m)" in
    arm64|aarch64) ARCH_IN=arm64 ;;
    *) ARCH_IN=x64 ;;
  esac
fi

XRAY_VER="v25.3.6"
case "$ARCH_IN" in
  arm64|aarch64)
    ARCH=arm64
    XRAY_ZIP="Xray-macos-arm64-v8a.zip"
    ;;
  x64|amd64|x86_64)
    ARCH=x64
    XRAY_ZIP="Xray-macos-64.zip"
    ;;
  *)
    echo "error: unknown arch '$ARCH_IN' (use arm64 or x64)" >&2
    exit 1
    ;;
esac

ENGINES="${ROOT}/src-tauri/engines"
XRAY_DST="${ENGINES}/xray"
OVPN_DST="${ENGINES}/openvpn"
TMP="${TMPDIR:-/tmp}/andvpn-bundle-engines-$$"
mkdir -p "$XRAY_DST" "$OVPN_DST" "$TMP"
cleanup() { rm -rf "$TMP"; }
trap cleanup EXIT

echo "== Bundling Xray (${ARCH}) =="
XRAY_URL="https://github.com/XTLS/Xray-core/releases/download/${XRAY_VER}/${XRAY_ZIP}"
curl -fsSL "$XRAY_URL" -o "${TMP}/xray.zip"
unzip -o "${TMP}/xray.zip" -d "${TMP}/xray-extract" >/dev/null
XRAY_BIN="$(find "${TMP}/xray-extract" -type f \( -name xray -o -name Xray \) | head -n1)"
if [ -z "$XRAY_BIN" ]; then
  echo "error: xray binary missing from ${XRAY_ZIP}" >&2
  exit 1
fi
cp "$XRAY_BIN" "${XRAY_DST}/xray"
chmod 755 "${XRAY_DST}/xray"
echo "Bundled ${XRAY_DST}/xray ($(wc -c < "${XRAY_DST}/xray" | tr -d ' ') bytes)"

echo "== Bundling OpenVPN via Homebrew (${ARCH}) =="
if ! command -v brew >/dev/null 2>&1; then
  echo "error: Homebrew is required to bundle OpenVPN on macOS CI" >&2
  exit 1
fi
brew list openvpn >/dev/null 2>&1 || brew install openvpn
brew list dylibbundler >/dev/null 2>&1 || brew install dylibbundler

OVPN_SRC="$(brew --prefix openvpn)/sbin/openvpn"
if [ ! -x "$OVPN_SRC" ]; then
  echo "error: openvpn not found at ${OVPN_SRC}" >&2
  exit 1
fi

rm -rf "${OVPN_DST:?}/"*
cp "$OVPN_SRC" "${OVPN_DST}/openvpn"
chmod 755 "${OVPN_DST}/openvpn"

# Relocate Homebrew dylibs next to the binary so the DMG does not need brew.
dylibbundler \
  -od -b \
  -x "${OVPN_DST}/openvpn" \
  -d "${OVPN_DST}/lib" \
  -p "@executable_path/lib/"

# Drop sample plugins if present (not required for client tunnels).
rm -rf "${OVPN_DST}/lib/openvpn" 2>/dev/null || true

if [ ! -x "${OVPN_DST}/openvpn" ]; then
  echo "error: bundled openvpn missing after dylibbundler" >&2
  exit 1
fi

# Smoke: binary should at least print usage / version without dyld failures.
if ! "${OVPN_DST}/openvpn" --version >/dev/null 2>&1; then
  echo "error: bundled openvpn failed to run (--version)" >&2
  exit 1
fi

echo "Bundled ${OVPN_DST}/openvpn ($(wc -c < "${OVPN_DST}/openvpn" | tr -d ' ') bytes)"
echo "OpenVPN libs: $(find "${OVPN_DST}/lib" -type f 2>/dev/null | wc -l | tr -d ' ') files"
echo "Done. Engines ready under ${ENGINES}"
