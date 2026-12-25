#!/bin/bash
# Builds AndVPN's SoftEther and IKEv2 helper (helpers/tunnel) for macOS or Linux.
# Usage: build-tunnel-helper.sh <engines/tunnel folder> [arm64|x64]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DST="${1:?usage: build-tunnel-helper.sh <output folder> [arm64|x64]}"
mkdir -p "$DST/licenses"
DST="$(cd "$DST" && pwd)"

case "${2:-}" in
  "") ;;
  arm64) export GOARCH=arm64 ;;
  x64) export GOARCH=amd64 ;;
  *) echo "error: unknown architecture $2" >&2; exit 1 ;;
esac

cd "$ROOT/helpers/tunnel"
CGO_ENABLED=0 go build -trimpath -ldflags "-s -w" -o "$DST/andvpn-tunnel" .
chmod 755 "$DST/andvpn-tunnel"

# The libraries built into the helper, and Go itself.
cp "$(go list -m -f '{{.Dir}}' github.com/xen0bit/veepin)/LICENSE" "$DST/licenses/veepin-MIT.txt"
cp "$(go list -m -f '{{.Dir}}' golang.org/x/crypto)/LICENSE" "$DST/licenses/go-BSD-3-Clause.txt"
chmod u+w "$DST"/licenses/*
echo "Built $DST/andvpn-tunnel"
