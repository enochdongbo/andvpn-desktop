#!/bin/bash
# Proves the Mac side of WireGuard Plus on one machine: a server interface and
# the app's backend with the bundled tools, talking over the loopback address.
# It shows the handshake, not that traffic reaches another computer.
# Usage (as root, after bundle-engines.sh): test-amneziawg.sh <cargo test binary>
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
TOOLS="${ROOT}/src-tauri/engines/wireguard"
TEST_BIN="${1:?usage: test-amneziawg.sh <cargo test binary>}"
TEST_NAME="vpn::backend::unix_amneziawg::tests::live_tunnel_through_bundled_tools"
TMP="$(mktemp -d)"
SERVER_IF=""

cleanup() {
  # amneziawg-go stops when its socket goes away.
  [ -z "$SERVER_IF" ] || rm -f "/var/run/amneziawg/${SERVER_IF}.sock"
  rm -rf "$TMP"
}
trap cleanup EXIT

umask 077
SERVER_KEY="$("$TOOLS/awg" genkey)"
CLIENT_KEY="$("$TOOLS/awg" genkey)"
SERVER_PUB="$(echo "$SERVER_KEY" | "$TOOLS/awg" pubkey)"
CLIENT_PUB="$(echo "$CLIENT_KEY" | "$TOOLS/awg" pubkey)"
VALUES="Jc = 5
Jmin = 8
Jmax = 80
S1 = 40
S2 = 77
H1 = 104857601
H2 = 209715202
H3 = 314572803
H4 = 419430404"

cat > "$TMP/server.conf" <<CONF
[Interface]
PrivateKey = $SERVER_KEY
ListenPort = 51830
$VALUES

[Peer]
PublicKey = $CLIENT_PUB
AllowedIPs = 100.90.0.2/32
CONF

cat > "$TMP/client.conf" <<CONF
[Interface]
PrivateKey = $CLIENT_KEY
Address = 100.90.0.2/32
MTU = 1280
$VALUES

[Peer]
PublicKey = $SERVER_PUB
AllowedIPs = 100.90.0.1/32
Endpoint = 127.0.0.1:51830
PersistentKeepalive = 25
CONF
sed 's/^H1 = .*/H1 = 999999999/' "$TMP/client.conf" > "$TMP/mismatch.conf"

WG_TUN_NAME_FILE="$TMP/server.name" "$TOOLS/amneziawg-go" utun
SERVER_IF="$(cat "$TMP/server.name")"
"$TOOLS/awg" setconf "$SERVER_IF" "$TMP/server.conf"
ifconfig "$SERVER_IF" up

env ANDVPN_AWG_TEST_CONF="$TMP/client.conf" \
  ANDVPN_AWG_TEST_BAD_CONF="$TMP/mismatch.conf" \
  "$TEST_BIN" --ignored --exact --nocapture "$TEST_NAME" | tee "$TMP/result.txt"
grep -q "1 passed" "$TMP/result.txt"
