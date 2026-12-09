#!/usr/bin/env bash
# AndVPN — allow run on Linux (AppImage +exec). Interim helper for file managers
# that download AppImages without the executable bit.
# Prefer the .deb on Ubuntu/Debian (no chmod needed).

set -euo pipefail

echo ""
echo "  AndVPN — Allow Install (Linux)"
echo "  ──────────────────────────────"
echo ""

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APPIMAGE=""

for root in "$SCRIPT_DIR" "$HOME/Downloads" "$HOME/Desktop" "$PWD"; do
  [ -d "$root" ] || continue
  hit="$(find "$root" -maxdepth 2 -type f -name 'AndVPN*_x64.AppImage' 2>/dev/null | head -n 1 || true)"
  if [ -n "${hit:-}" ]; then
    APPIMAGE="$hit"
    break
  fi
done

if [ -z "$APPIMAGE" ]; then
  echo "  Could not find AndVPN_*_x64.AppImage."
  echo "  On Ubuntu/Debian prefer the .deb: open it from your file manager."
  echo "  Or download the AppImage next to this script and re-run."
  exit 1
fi

echo "  Found: $APPIMAGE"
echo "  Marking executable…"
chmod +x "$APPIMAGE"
echo "  Launching…"
exec "$APPIMAGE" "$@"
