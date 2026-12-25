#!/bin/bash
# Builds a SoftEther server from source for the Mac test. SoftEther publishes no
# ready server for Apple silicon, and Homebrew has none.
# Usage: build-softether-test-server.sh <empty work folder>
# The server ends up in <work folder>/src/build.
set -euo pipefail
WORK="${1:?usage: build-softether-test-server.sh <work folder>}"
TAG=5.02.5187
COMMIT=5d1ce1a2cd3e3681ff60f52db42a1b98280e0162

brew install cmake pkg-config openssl@3 libsodium readline ncurses
git clone --quiet --depth 1 --branch "$TAG" --recurse-submodules --shallow-submodules \
  https://github.com/SoftEtherVPN/SoftEtherVPN.git "$WORK/src"
test "$(git -C "$WORK/src" rev-parse HEAD)" = "$COMMIT"

prefixes=""
for name in openssl@3 libsodium readline ncurses; do
  prefixes="${prefixes}$(brew --prefix "$name");"
done
# A bundled library asks for a CMake older than CMake 4 accepts by default.
cmake -S "$WORK/src" -B "$WORK/src/build" -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_POLICY_VERSION_MINIMUM=3.5 \
  -DCMAKE_PREFIX_PATH="$prefixes" >/dev/null
cmake --build "$WORK/src/build" --parallel 4 >/dev/null
test -x "$WORK/src/build/vpnserver"
test -x "$WORK/src/build/vpncmd"
