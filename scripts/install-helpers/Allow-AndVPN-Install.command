#!/bin/bash
# AndVPN — allow install on macOS without Developer ID / notarization (interim).
# Double-click this file after dragging AndVPN.app to Applications.
# First time: right-click → Open → Open (macOS may quarantine this helper too).
# Paid Apple notarization later removes the need for this helper.

set -euo pipefail

clear 2>/dev/null || true
echo ""
echo "  AndVPN — Allow Install (macOS)"
echo "  ────────────────────────────────"
echo "  Clears download quarantine so Gatekeeper stops calling the app"
echo "  \"damaged\". This does NOT replace Apple Developer ID notarization."
echo ""

APP=""
for candidate in \
  "/Applications/AndVPN.app" \
  "$HOME/Applications/AndVPN.app" \
  "/Applications/AndVPN Desktop.app"
do
  if [ -d "$candidate" ]; then
    APP="$candidate"
    break
  fi
done

# Also search common Downloads / Desktop copies (user may not have dragged yet).
if [ -z "$APP" ]; then
  for base in "$HOME/Downloads" "$HOME/Desktop" "$HOME"; do
    [ -d "$base" ] || continue
    found="$(find "$base" -maxdepth 3 -type d -name 'AndVPN.app' 2>/dev/null | head -n 1 || true)"
    if [ -n "${found:-}" ]; then
      APP="$found"
      break
    fi
  done
fi

if [ -z "$APP" ]; then
  echo "  Could not find AndVPN.app."
  echo "  1) Open the AndVPN .dmg → drag AndVPN to Applications"
  echo "  2) Run this helper again"
  echo ""
  read -r -p "  Press Return to open Applications, then re-run this helper… " _
  open /Applications 2>/dev/null || true
  exit 1
fi

echo "  Found: $APP"
echo "  Removing quarantine attributes…"
xattr -cr "$APP" 2>/dev/null || true

# Clear quarantine on nearby DMG if present (helps re-open the disk image).
for dmg in "$HOME/Downloads"/AndVPN*.dmg "$HOME/Desktop"/AndVPN*.dmg; do
  if [ -f "$dmg" ]; then
    xattr -cr "$dmg" 2>/dev/null || true
  fi
done

echo "  Done."
echo ""
echo "  If macOS still blocks AndVPN:"
echo "    System Settings → Privacy & Security → scroll to Security"
echo "    → click Open Anyway for AndVPN (or this helper)."
echo ""

# Best-effort open Privacy & Security (macOS Ventura+); ignore failures.
open "x-apple.systempreferences:com.apple.preference.security?Privacy" 2>/dev/null \
  || open "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension" 2>/dev/null \
  || true

sleep 1
echo "  Launching AndVPN…"
open "$APP" || {
  echo "  Launch failed. Use Privacy & Security → Open Anyway, then open AndVPN from Applications."
  read -r -p "  Press Return to close… " _
  exit 1
}

echo ""
echo "  If AndVPN opened, you can close this window."
read -r -p "  Press Return to close… " _
exit 0
