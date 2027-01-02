#!/bin/sh
# Xcode build phase: builds the screens and the Rust core as a static library.
set -eu
export PATH="$HOME/.cargo/bin:$PATH:/opt/homebrew/bin:/usr/local/bin"
cd "$SRCROOT/.."

VITE_STORE=1 npm run build

# The store app has its own bundle id and no self-updater.
export TAURI_CONFIG='{"identifier":"com.ekddigital.andvpn","bundle":{"createUpdaterArtifacts":false},"app":{"security":{"capabilities":["default"]}}}'

built=""
for arch in $ARCHS; do
  case "$arch" in
    arm64) target=aarch64-apple-darwin ;;
    x86_64) target=x86_64-apple-darwin ;;
    *) echo "error: no Rust target for $arch" >&2; exit 1 ;;
  esac
  # Xcode puts its bare toolchain first on PATH, so the C compiler has to be
  # told where the SDK is.
  SDKROOT="$(xcrun --sdk macosx --show-sdk-path)" MACOSX_DEPLOYMENT_TARGET="$MACOSX_DEPLOYMENT_TARGET" \
    cargo rustc --manifest-path src-tauri/Cargo.toml --release --lib \
    --target "$target" --crate-type staticlib \
    --no-default-features --features "store,tauri/custom-protocol${ANDVPN_EXTRA_FEATURES:+,$ANDVPN_EXTRA_FEATURES}"
  built="$built src-tauri/target/$target/release/libandvpn_desktop_lib.a"
done

mkdir -p "$BUILT_PRODUCTS_DIR"
lipo -create -output "$BUILT_PRODUCTS_DIR/libandvpn_store.a" $built
