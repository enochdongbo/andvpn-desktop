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

# hdiutil detach is flaky under CI load (Intel runners often exit 16 / resource busy).
# Always force + retry; never fail the pack solely because detach raced.
detach_mount() {
  local mp="$1"
  local attempt
  local attached
  [ -e "${mp}" ] || return 0
  for attempt in 1 2 3 4 5 6; do
    if hdiutil detach "${mp}" -force >/dev/null 2>&1; then
      return 0
    fi
    sleep "${attempt}"
  done
  attached="$(mount | /usr/bin/awk -v mp="${mp}" 'index($0, mp) {print $1; exit}' || true)"
  if [ -n "${attached}" ]; then
    hdiutil detach "${attached}" -force >/dev/null 2>&1 || true
  fi
  return 0
}

attach_image() {
  local image="$1"
  local mp="$2"
  local readonly_flag="${3:-}"
  local attempt
  mkdir -p "${mp}"
  for attempt in 1 2 3 4 5; do
    # -nobrowse keeps the volume out of Finder (required for reliable CI).
    # Finder AppleScript cannot see -nobrowse mounts (error -1728).
    if [ "${readonly_flag}" = "readonly" ]; then
      if hdiutil attach "${image}" -mountpoint "${mp}" -nobrowse -readonly -quiet; then
        return 0
      fi
    else
      if hdiutil attach "${image}" -mountpoint "${mp}" -nobrowse -quiet; then
        return 0
      fi
    fi
    echo "warning: hdiutil attach attempt ${attempt} failed; retrying…" >&2
    detach_mount "${mp}"
    sleep $((attempt * 2))
  done
  echo "error: hdiutil attach failed after retries: ${image}" >&2
  return 1
}

cleanup() {
  detach_mount "${MOUNT}"
  detach_mount "${STAGE}/verify"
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

# Unique RW volname avoids colliding with a leftover /Volumes/AndVPN from Tauri's
# earlier DMG step. diskutil rename restores the user-facing "AndVPN" label before convert.
RW_VOLUME_NAME="${VOLUME_NAME}-Pack-$$"
hdiutil create -megabytes "${SIZE_MB}" -fs HFS+ -volname "${RW_VOLUME_NAME}" -o "${RW_DMG}" >/dev/null
attach_image "${RW_DMG}" "${MOUNT}"

/usr/bin/ditto "${APP}" "${MOUNT}/AndVPN.app"
/usr/bin/ditto "${INSTALLER_DIR}/Install AndVPN.app" "${MOUNT}/Install AndVPN.app"
ln -s /Applications "${MOUNT}/Applications"

# Icon layout via Finder requires a browsable /Volumes/<name> mount. -nobrowse mounts
# are invisible to Finder (Can't get disk … −1728). Layout is cosmetic only.
# Under CI, skip Finder entirely — launching it after -nobrowse attach makes Intel
# hdiutil detach return 16 and failed the 0.1.32 macOS x64 release job.
if [ -z "${CI:-}" ] && [ -z "${ANDVPN_DMG_SKIP_FINDER_LAYOUT:-}" ]; then
  sync || true
  detach_mount "${MOUNT}"
  LAYOUT_OK=0
  for attempt in 1 2 3; do
    if hdiutil attach "${RW_DMG}" -owners on >/dev/null 2>&1 \
      && [ -d "/Volumes/${RW_VOLUME_NAME}" ]; then
      LAYOUT_OK=1
      break
    fi
    detach_mount "/Volumes/${RW_VOLUME_NAME}"
    sleep $((attempt * 2))
  done
  if [ "${LAYOUT_OK}" -eq 1 ]; then
    for attempt in 1 2 3 4 5 6 7 8; do
      if /usr/bin/osascript -e "tell application \"Finder\" to get disk \"${RW_VOLUME_NAME}\"" >/dev/null 2>&1; then
        break
      fi
      sleep 1
    done
    set +e
    /usr/bin/osascript >/dev/null 2>&1 <<EOF
tell application "Finder"
  tell disk "${RW_VOLUME_NAME}"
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
    /usr/bin/osascript >/dev/null 2>&1 <<EOF
tell application "Finder"
  try
    close (every window whose name is "${RW_VOLUME_NAME}")
  end try
end tell
EOF
    set -e
  else
    echo "warning: skipping Finder DMG icon layout (volume not browsable)" >&2
  fi
  detach_mount "/Volumes/${RW_VOLUME_NAME}"
  attach_image "${RW_DMG}" "${MOUNT}"
else
  echo "Skipping Finder DMG icon layout under CI (avoids −1728 / detach race); Install AndVPN.app still embedded."
fi

# Restore the user-facing volume label shown when the DMG is opened.
/usr/sbin/diskutil rename "${MOUNT}" "${VOLUME_NAME}" >/dev/null 2>&1 || true

sync || true
detach_mount "${MOUNT}"
rmdir "${MOUNT}" 2>/dev/null || true
mkdir -p "${MOUNT}"

FINAL_TMP="${STAGE}/andvpn-final.dmg"
hdiutil convert "${RW_DMG}" -format UDZO -imagekey zlib-level=9 -o "${FINAL_TMP}" >/dev/null

mkdir -p "$(dirname "${DMG}")"
mv -f "${FINAL_TMP}" "${DMG}"

# Verify installer is present
VERIFY_MP="${STAGE}/verify"
attach_image "${DMG}" "${VERIFY_MP}" readonly
if [ ! -d "${VERIFY_MP}/Install AndVPN.app" ] || [ ! -d "${VERIFY_MP}/AndVPN.app" ]; then
  echo "error: packed DMG missing Install AndVPN.app or AndVPN.app" >&2
  detach_mount "${VERIFY_MP}"
  exit 1
fi
detach_mount "${VERIFY_MP}"

echo "Packed installer DMG: ${DMG}"
