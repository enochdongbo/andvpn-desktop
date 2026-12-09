#!/bin/bash
# Build a branded shell-wrapped "Install AndVPN.app" for the interim unsigned DMG.
# Usage: build-install-andvpn-app.sh <output-dir>
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT_DIR="${1:-${ROOT}/dist/macos-installer}"
APP_NAME="Install AndVPN.app"
APP_PATH="${OUT_DIR}/${APP_NAME}"
ICON_SRC="${ROOT}/src-tauri/icons/icon.icns"
SCRIPT_SRC="${ROOT}/scripts/macos/install-andvpn.sh"

if [ ! -f "${SCRIPT_SRC}" ]; then
  echo "error: missing ${SCRIPT_SRC}" >&2
  exit 1
fi
if [ ! -f "${ICON_SRC}" ]; then
  echo "error: missing ${ICON_SRC}" >&2
  exit 1
fi

rm -rf "${APP_PATH}"
mkdir -p "${APP_PATH}/Contents/MacOS" "${APP_PATH}/Contents/Resources"

# Executable name must match CFBundleExecutable (no .sh suffix).
cp "${SCRIPT_SRC}" "${APP_PATH}/Contents/MacOS/Install AndVPN"
chmod 755 "${APP_PATH}/Contents/MacOS/Install AndVPN"
cp "${ICON_SRC}" "${APP_PATH}/Contents/Resources/AppIcon.icns"

cat > "${APP_PATH}/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleDisplayName</key>
  <string>Install AndVPN</string>
  <key>CFBundleExecutable</key>
  <string>Install AndVPN</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundleIdentifier</key>
  <string>com.ekddigital.andvpn.install</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>Install AndVPN</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>1.0</string>
  <key>CFBundleVersion</key>
  <string>1</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSHumanReadableCopyright</key>
  <string>Copyright © EKD Digital</string>
</dict>
</plist>
PLIST

# No Mach-O binary — LaunchServices runs the shell script via shebang.
# Avoid ad-hoc codesign here; a broken/ad-hoc signature + quarantine triggers "damaged".

echo "Built ${APP_PATH}"
