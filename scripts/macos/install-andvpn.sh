#!/bin/bash
# Install AndVPN — run from the DMG as "Install AndVPN.app".
# Copies AndVPN.app to /Applications, clears quarantine on the installed copy
# (DMG volumes are read-only; xattr must run after copy), then launches AndVPN.
set -euo pipefail

APP_NAME="AndVPN.app"
DEST="/Applications/${APP_NAME}"

dialog() {
  local message="$1"
  local title="${2:-AndVPN}"
  /usr/bin/osascript - "${message}" "${title}" <<'APPLESCRIPT'
on run argv
  set msg to item 1 of argv
  set ttl to item 2 of argv
  display dialog msg buttons {"OK"} default button 1 with title ttl
end run
APPLESCRIPT
}

notify() {
  local message="$1"
  /usr/bin/osascript - "${message}" <<'APPLESCRIPT'
on run argv
  display notification (item 1 of argv) with title "AndVPN"
end run
APPLESCRIPT
}

# Contents/MacOS → Contents → Install AndVPN.app → DMG (or folder) root
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
INSTALLER_APP="$(cd "${SCRIPT_DIR}/../.." && pwd)"
DMG_ROOT="$(cd "${INSTALLER_APP}/.." && pwd)"

# Best-effort: clear quarantine on this installer if it was copied to a writable volume.
/usr/bin/xattr -cr "${INSTALLER_APP}" >/dev/null 2>&1 || true

SOURCE=""
if [ -d "${DMG_ROOT}/${APP_NAME}" ]; then
  SOURCE="${DMG_ROOT}/${APP_NAME}"
elif [ -d "${DEST}" ]; then
  SOURCE="${DEST}"
else
  dialog "AndVPN.app was not found next to Install AndVPN.

Keep the DMG open and double-click Install AndVPN from that window (do not move Install AndVPN alone)." "AndVPN"
  exit 1
fi

notify "Installing AndVPN…"

if [ "${SOURCE}" != "${DEST}" ]; then
  if [ -e "${DEST}" ]; then
    /bin/rm -rf "${DEST}"
  fi
  /usr/bin/ditto "${SOURCE}" "${DEST}"
fi

# Quarantine is applied on download; clearing must happen on the writable install.
/usr/bin/xattr -cr "${DEST}" >/dev/null 2>&1 || true
/usr/bin/xattr -dr com.apple.quarantine "${DEST}" >/dev/null 2>&1 || true

# Register with Launch Services so Spotlight (Cmd+Space) and Finder .andvpn
# icons pick up CFBundleName / document types for both arm64 and x64 installs.
LSREGISTER="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
if [ -x "${LSREGISTER}" ]; then
  "${LSREGISTER}" -f "${DEST}" >/dev/null 2>&1 || true
fi
# Nudge Spotlight to index /Applications/AndVPN.app
/usr/bin/mdimport "${DEST}" >/dev/null 2>&1 || true

# Launch the installed app (not the DMG copy).
/usr/bin/open "${DEST}"

dialog "AndVPN is installed in Applications and opening now.

Spotlight: press Cmd+Space and type AndVPN (may take a few seconds after install).

If macOS still shows a warning, open System Settings → Privacy & Security → Open Anyway for AndVPN, then tap Continue anyway in AndVPN.

Until Apple notarization is enabled, always use Install AndVPN from the DMG (do not open AndVPN.app directly from the disk image)." "AndVPN"

exit 0
