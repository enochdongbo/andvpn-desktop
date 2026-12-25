#!/bin/bash
# Bundle Xray + relocatable OpenVPN + WireGuard tools into src-tauri/engines/
# for the macOS DMG. Usage: bundle-engines.sh [arm64|x64]
# Requires: curl, unzip, git, go, brew (openvpn, wireguard-tools, dylibbundler).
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
WG_DST="${ENGINES}/wireguard"
TMP="${TMPDIR:-/tmp}/andvpn-bundle-engines-$$"
mkdir -p "$XRAY_DST" "$OVPN_DST" "$WG_DST" "$TMP"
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

if ! command -v brew >/dev/null 2>&1; then
  echo "error: Homebrew is required to bundle OpenVPN/WireGuard on macOS CI" >&2
  exit 1
fi
brew list dylibbundler >/dev/null 2>&1 || brew install dylibbundler

echo "== Bundling OpenVPN via Homebrew (${ARCH}) =="
brew list openvpn >/dev/null 2>&1 || brew install openvpn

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

echo "== Bundling WireGuard tools via Homebrew (${ARCH}) =="
brew list wireguard-tools >/dev/null 2>&1 || brew install wireguard-tools

WG_PREFIX="$(brew --prefix wireguard-tools)"
WG_BIN="$(command -v wg || true)"
WG_QUICK="$(command -v wg-quick || true)"
# Prefer brew cellar paths when PATH resolution is ambiguous on CI.
[ -x "${WG_PREFIX}/bin/wg" ] && WG_BIN="${WG_PREFIX}/bin/wg"
[ -x "${WG_PREFIX}/bin/wg-quick" ] && WG_QUICK="${WG_PREFIX}/bin/wg-quick"
if [ ! -x "$WG_BIN" ] || [ ! -x "$WG_QUICK" ]; then
  echo "error: wg / wg-quick missing after brew install wireguard-tools" >&2
  exit 1
fi

rm -rf "${WG_DST:?}/"*
cp "$WG_BIN" "${WG_DST}/wg"
cp "$WG_QUICK" "${WG_DST}/wg-quick"
chmod 755 "${WG_DST}/wg" "${WG_DST}/wg-quick"

# Relocate any dylibs for `wg` (wg-quick is a shell script).
if file "${WG_DST}/wg" | grep -qi 'Mach-O'; then
  dylibbundler \
    -od -b \
    -x "${WG_DST}/wg" \
    -d "${WG_DST}/lib" \
    -p "@executable_path/lib/" || true
fi

# wg-quick needs bash 4+ (macOS has 3.2) and wireguard-go. The app puts this
# folder first on PATH, so wg-quick's "env bash" finds the copy here.
brew list bash >/dev/null 2>&1 || brew install bash
brew list wireguard-go >/dev/null 2>&1 || brew install wireguard-go
cp "$(brew --prefix bash)/bin/bash" "${WG_DST}/bash"
cp "$(brew --prefix wireguard-go)/bin/wireguard-go" "${WG_DST}/wireguard-go"
chmod 755 "${WG_DST}/bash" "${WG_DST}/wireguard-go"
dylibbundler -of -cd -b -x "${WG_DST}/bash" -d "${WG_DST}/lib" -p "@executable_path/lib/"
# (After the step above: its -od empties the lib folder.)

if [ ! -x "${WG_DST}/wg" ] || [ ! -x "${WG_DST}/wg-quick" ]; then
  echo "error: bundled WireGuard tools missing" >&2
  exit 1
fi
if ! "${WG_DST}/wg" version >/dev/null 2>&1 && ! "${WG_DST}/wg" help >/dev/null 2>&1; then
  echo "warning: bundled wg did not respond to version/help (continuing)"
fi

# With no arguments wg-quick prints its usage (and exits 1), but only after
# its bash check.
WG_SAYS="$(env -i PATH="${WG_DST}:/usr/bin:/bin:/usr/sbin:/sbin" "${WG_DST}/wg-quick" 2>&1 || true)"
if [[ "$WG_SAYS" != *"Usage: wg-quick"* ]]; then
  echo "error: bundled wg-quick cannot run on a Mac without Homebrew" >&2
  exit 1
fi
[ -x "${WG_DST}/wireguard-go" ] || { echo "error: wireguard-go missing" >&2; exit 1; }

echo "Bundled ${WG_DST}/wg + wg-quick + bash + wireguard-go"

# WireGuard Plus lives beside them and shares the bash above.
bash "${ROOT}/scripts/build-amneziawg.sh" "${WG_DST}" "${ARCH}"
AWG_SAYS="$(env -i PATH="${WG_DST}:/usr/bin:/bin:/usr/sbin:/sbin" "${WG_DST}/awg-quick" 2>&1 || true)"
if [[ "$AWG_SAYS" != *"Usage: awg-quick"* ]]; then
  echo "error: bundled awg-quick cannot run on a Mac without Homebrew" >&2
  exit 1
fi
bash "${ROOT}/scripts/build-tunnel-helper.sh" "${ENGINES}/tunnel" "${ARCH}"
echo "Done. Engines ready under ${ENGINES}"
