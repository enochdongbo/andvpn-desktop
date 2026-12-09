#!/bin/bash
# Rebuild a DMG so Install AndVPN.app is the primary action (unsigned interim).
# Usage:
#   pack-dmg-with-installer.sh --app /path/AndVPN.app --dmg /path/out.dmg
#   pack-dmg-with-installer.sh --from-tauri-target aarch64-apple-darwin
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
APP=""
DMG=""
VOLUME_NAME="AndVPN"
TAURI_TARGET=""

while [ $# -gt 0 ]; do
  case "$1" in
    --app) APP="${2:-}"; shift 2 ;;
    --dmg) DMG="${2:-}"; shift 2 ;;
    --volume-name) VOLUME_NAME="${2:-}"; shift 2 ;;
    --from-tauri-target) TAURI_TARGET="${2:-}"; shift 2 ;;
    *) echo "error: unknown arg: $1" >&2; exit 1 ;;
  esac
done

if [ -n "${TAURI_TARGET}" ]; then
  bundle_macos="${ROOT}/src-tauri/target/${TAURI_TARGET}/release/bundle/macos"
  bundle_dmg="${ROOT}/src-tauri/target/${TAURI_TARGET}/release/bundle/dmg"
  APP="$(find "${bundle_macos}" -maxdepth 1 -type d -name '*.app' ! -name 'Install *.app' -print -quit)"
  DMG="$(find "${bundle_dmg}" -maxdepth 1 -type f -name '*.dmg' -print -quit)"
  if [ -z "${APP}" ] || [ -z "${DMG}" ]; then
    echo "error: could not find AndVPN.app / .dmg under ${TAURI_TARGET} bundle" >&2
    exit 1
  fi
fi

if [ -z "${APP}" ] || [ -z "${DMG}" ]; then
  echo "error: require --app and --dmg (or --from-tauri-target)" >&2
  exit 1
fi
if [ ! -d "${APP}" ]; then
  echo "error: app not found: ${APP}" >&2
  exit 1
fi

STAGE="$(mktemp -d "${TMPDIR:-/tmp}/andvpn-dmg.XXXXXX")"
INSTALLER_DIR="${STAGE}/installer"
RW_DMG="${STAGE}/andvpn-rw.dmg"
MOUNT="${STAGE}/mnt"
cleanup() {
  if [ -d "${MOUNT}" ]; then
    hdiutil detach "${MOUNT}" -force >/dev/null 2>&1 || true
  fi
  rm -rf "${STAGE}"
}
trap cleanup EXIT

mkdir -p "${INSTALLER_DIR}" "${MOUNT}"
bash "${ROOT}/scripts/macos/build-install-andvpn-app.sh" "${INSTALLER_DIR}"

# Size: app + installer + headroom
APP_KB="$(du -sk "${APP}" | awk '{print $1}')"
INSTALLER_KB="$(du -sk "${INSTALLER_DIR}/Install AndVPN.app" | awk '{print $1}')"
SIZE_MB=$(( (APP_KB + INSTALLER_KB) / 1024 + 40 ))
if [ "${SIZE_MB}" -lt 80 ]; then SIZE_MB=80; fi

hdiutil create -megabytes "${SIZE_MB}" -fs HFS+ -volname "${VOLUME_NAME}" -o "${RW_DMG}" >/dev/null
hdiutil attach "${RW_DMG}" -mountpoint "${MOUNT}" -nobrowse -quiet

/usr/bin/ditto "${APP}" "${MOUNT}/AndVPN.app"
/usr/bin/ditto "${INSTALLER_DIR}/Install AndVPN.app" "${MOUNT}/Install AndVPN.app"
ln -s /Applications "${MOUNT}/Applications"

# Layout: Install AndVPN centered as the obvious primary action.
# Best-effort only — Finder AppleScript is flaky on CI (disk name race / -1728).
# Never let window chrome fail the DMG pack (arm64/x64 release gate).
/usr/bin/osascript <<EOF >/dev/null 2>&1 || echo "warning: Finder DMG icon layout skipped (non-fatal)"
tell application "Finder"
  tell disk "${VOLUME_NAME}"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {100, 100, 760, 480}
    set opts to the icon view options of container window
    set arrangement of opts to not arranged
    set icon size of opts to 96
    set position of item "Install AndVPN.app" of container window to {330, 170}
    set position of item "AndVPN.app" of container window to {120, 300}
    set position of item "Applications" of container window to {540, 300}
    update without registering applications
    delay 1
    close
  end tell
end tell
EOF

# Close any Finder window still holding the volume, then force-detach.
/usr/bin/osascript >/dev/null 2>&1 <<EOF || true
tell application "Finder"
  try
    close (every window whose name is "${VOLUME_NAME}")
  end try
end tell
EOF
sync || true
for _ in 1 2 3 4 5; do
  if hdiutil detach "${MOUNT}" -force -quiet; then
    break
  fi
  sleep 1
done
# Re-create mount dir for safety after detach
rmdir "${MOUNT}" 2>/dev/null || true
mkdir -p "${MOUNT}"

FINAL_TMP="${STAGE}/andvpn-final.dmg"
hdiutil convert "${RW_DMG}" -format UDZO -imagekey zlib-level=9 -o "${FINAL_TMP}" >/dev/null

mkdir -p "$(dirname "${DMG}")"
mv -f "${FINAL_TMP}" "${DMG}"

# Verify installer is present
VERIFY_MP="${STAGE}/verify"
mkdir -p "${VERIFY_MP}"
hdiutil attach "${DMG}" -mountpoint "${VERIFY_MP}" -nobrowse -readonly -quiet
if [ ! -d "${VERIFY_MP}/Install AndVPN.app" ] || [ ! -d "${VERIFY_MP}/AndVPN.app" ]; then
  echo "error: packed DMG missing Install AndVPN.app or AndVPN.app" >&2
  hdiutil detach "${VERIFY_MP}" -force >/dev/null 2>&1 || true
  exit 1
fi
hdiutil detach "${VERIFY_MP}" -quiet

echo "Packed installer DMG: ${DMG}"
