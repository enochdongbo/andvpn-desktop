#!/bin/bash
# Build AmneziaWG (WireGuard Plus) for macOS or Linux from pinned upstream tags:
# awg, awg-quick and amneziawg-go, with their licences.
# Usage: build-amneziawg.sh <dest-dir> [arm64|x64]
# Requires: git, go (1.25+, or a go that may download it), make, a C compiler.
set -euo pipefail

# amneziawg-go: the version the Android app ships, which works with our server.
GO_REPO="https://github.com/amnezia-vpn/amneziawg-go"
GO_TAG="v3.1.20260814"
GO_COMMIT="1b86b2ae0e493e7ea93f8c1a0f0cb6735b1551f1"
TOOLS_REPO="https://github.com/amnezia-vpn/amneziawg-tools"
TOOLS_TAG="v3.1.20260812"
TOOLS_COMMIT="ee0f0a9aa34ff0a0da4b3433b9512781cfe02843"

DEST="${1:?usage: build-amneziawg.sh <dest-dir> [arm64|x64]}"
mkdir -p "$DEST"
DEST="$(cd "$DEST" && pwd)"
case "${2:-$(uname -m)}" in
  arm64|aarch64) GOARCH=arm64; CC_ARCH=arm64 ;;
  *) GOARCH=amd64; CC_ARCH=x86_64 ;;
esac
OS="$(uname -s | tr '[:upper:]' '[:lower:]')"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# A tag can be moved upstream; the commit cannot.
fetch() {
  local repo="$1" tag="$2" commit="$3" dir="$4"
  git -c advice.detachedHead=false clone --quiet --depth 1 --branch "$tag" "$repo" "$dir"
  if [ "$(git -C "$dir" rev-parse HEAD)" != "$commit" ]; then
    echo "error: ${repo} ${tag} is not the pinned commit ${commit}" >&2
    exit 1
  fi
}
fetch "$GO_REPO" "$GO_TAG" "$GO_COMMIT" "$TMP/go"
fetch "$TOOLS_REPO" "$TOOLS_TAG" "$TOOLS_COMMIT" "$TMP/tools"

echo "== Building amneziawg-go ${GO_TAG} (${OS}/${GOARCH}) =="
(cd "$TMP/go" && CGO_ENABLED=0 GOARCH="$GOARCH" go build -trimpath -ldflags="-s -w" -o "$DEST/amneziawg-go" .)

echo "== Building awg ${TOOLS_TAG} =="
if [ "$OS" = "darwin" ]; then
  MACOSX_DEPLOYMENT_TARGET=11.0 make -C "$TMP/tools/src" CC="cc -arch ${CC_ARCH}" wg >/dev/null
else
  make -C "$TMP/tools/src" wg >/dev/null
fi
cp "$TMP/tools/src/wg" "$DEST/awg"
cp "$TMP/tools/src/wg-quick/${OS}.bash" "$DEST/awg-quick"

PATCH_NOTE="none"
if [ "$OS" = "darwin" ]; then
  # The macOS script of this tag still calls "wg" and looks for the interface
  # name under /var/run/wireguard, so it cannot bring up an AmneziaWG tunnel.
  sed -E -i '' \
    -e 's/(^|[^a-z])wg (show|setconf|showconf)/\1awg \2/g' \
    -e 's#/var/run/wireguard/#/var/run/amneziawg/#g' \
    "$DEST/awg-quick"
  if grep -qE '(^|[^a-z])wg (show|setconf|showconf)|/var/run/wireguard' "$DEST/awg-quick"; then
    echo "error: awg-quick still refers to plain WireGuard" >&2
    exit 1
  fi
  PATCH_NOTE="awg-quick: 'wg' commands renamed to 'awg'; /var/run/wireguard to /var/run/amneziawg"
fi
chmod 755 "$DEST/awg" "$DEST/awg-quick" "$DEST/amneziawg-go"

mkdir -p "$DEST/licenses"
cp "$TMP/go/LICENSE" "$DEST/licenses/amneziawg-go-MIT.txt"
cp "$TMP/tools/COPYING" "$DEST/licenses/amneziawg-tools-GPL-2.0.txt"
cat > "$DEST/licenses/amneziawg-SOURCE.txt" <<SOURCE
amneziawg-go (MIT)
  ${GO_REPO}/tree/${GO_TAG}  commit ${GO_COMMIT}
amneziawg-tools: awg and awg-quick (GPL-2.0), separate programs AndVPN runs
  ${TOOLS_REPO}/tree/${TOOLS_TAG}  commit ${TOOLS_COMMIT}
  Changes: ${PATCH_NOTE}
  Built by scripts/build-amneziawg.sh in the AndVPN desktop source.
SOURCE

"$DEST/awg" --version
"$DEST/amneziawg-go" --version | head -n1
echo "Built AmneziaWG into ${DEST}"
