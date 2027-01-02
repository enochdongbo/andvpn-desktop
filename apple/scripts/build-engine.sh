#!/bin/sh
# Xcode build phase: compiles the Go tunnel engine into libwg-go.a for macOS.
set -eu
export PATH="$PATH:/opt/homebrew/bin:/usr/local/bin:/usr/local/go/bin"

command -v go >/dev/null 2>&1 || { echo "error: install Go 1.26 or newer" >&2; exit 1; }

export DEPLOYMENT_TARGET_CLANG_FLAG_NAME=mmacosx-version-min
export DEPLOYMENT_TARGET_CLANG_ENV_NAME=MACOSX_DEPLOYMENT_TARGET
exec /usr/bin/make -C "$SRCROOT/TunnelEngine/Sources/WireGuardKitGo" build \
  PLATFORM_NAME=macosx SDKROOT="$SDKROOT" ARCHS="$ARCHS" \
  CONFIGURATION_BUILD_DIR="$BUILT_PRODUCTS_DIR" \
  CONFIGURATION_TEMP_DIR="$CONFIGURATION_TEMP_DIR"
