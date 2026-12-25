#!/bin/bash
# Builds AndVPN's SoftEther helper (helpers/softether) for macOS or Linux.
# Usage: build-softether.sh <engines/softether folder> [arm64|x64]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DST="${1:?usage: build-softether.sh <output folder> [arm64|x64]}"
mkdir -p "$DST/licenses"
DST="$(cd "$DST" && pwd)"

case "${2:-}" in
  "") ;;
  arm64) export GOARCH=arm64 ;;
  x64) export GOARCH=amd64 ;;
  *) echo "error: unknown architecture $2" >&2; exit 1 ;;
esac

cd "$ROOT/helpers/softether"
CGO_ENABLED=0 go build -trimpath -ldflags "-s -w" -o "$DST/andvpn-softether" .
chmod 755 "$DST/andvpn-softether"

# The libraries built into the helper, and Go itself.
cp "$(go list -m -f '{{.Dir}}' github.com/xen0bit/veepin)/LICENSE" "$DST/licenses/veepin-MIT.txt"
cp "$(go list -m -f '{{.Dir}}' golang.org/x/crypto)/LICENSE" "$DST/licenses/go-BSD-3-Clause.txt"
chmod u+w "$DST"/licenses/*
echo "Built $DST/andvpn-softether"
