#!/bin/bash
# Proves WireGuard Plus on Linux: an AmneziaWG server in one network namespace,
# the app's backend and bundled tools in another, a real handshake and ping.
# Usage (as root, after bundle-engines.sh): test-amneziawg.sh <cargo test binary>
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
TOOLS="${ROOT}/src-tauri/engines/wireguard"
TEST_BIN="$(readlink -f "${1:?usage: test-amneziawg.sh <cargo test binary>}")"
TEST_NAME="vpn::backend::unix_amneziawg::tests::live_tunnel_through_bundled_tools"
TMP="$(mktemp -d)"
SRV=andvpn-srv
CLI=andvpn-cli

cleanup() {
  for ns in "$SRV" "$CLI"; do
    ip netns pids "$ns" 2>/dev/null | xargs -r kill 2>/dev/null || true
    ip netns del "$ns" 2>/dev/null || true
  done
  rm -rf "$TMP"
}
trap cleanup EXIT

# Two "computers" joined by a cable. The client's whole traffic may go into the
# tunnel without touching this machine's own network.
ip netns add "$SRV"
ip netns add "$CLI"
ip link add veth-srv netns "$SRV" type veth peer name veth-cli netns "$CLI"
ip -n "$SRV" addr add 10.200.0.1/24 dev veth-srv
ip -n "$CLI" addr add 10.200.0.2/24 dev veth-cli
ip -n "$SRV" link set veth-srv up
ip -n "$CLI" link set veth-cli up
ip -n "$SRV" link set lo up
ip -n "$CLI" link set lo up
ip -n "$CLI" route add default via 10.200.0.1

umask 077
SERVER_KEY="$("$TOOLS/awg" genkey)"
CLIENT_KEY="$("$TOOLS/awg" genkey)"
SERVER_PUB="$(echo "$SERVER_KEY" | "$TOOLS/awg" pubkey)"
CLIENT_PUB="$(echo "$CLIENT_KEY" | "$TOOLS/awg" pubkey)"
# The kind of values scripts/server/protocols.sh gives the real server.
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
AllowedIPs = 0.0.0.0/0
Endpoint = 10.200.0.1:51830
PersistentKeepalive = 25
CONF
sed 's/^H1 = .*/H1 = 999999999/' "$TMP/client.conf" > "$TMP/mismatch.conf"

ip netns exec "$SRV" "$TOOLS/amneziawg-go" awg-srv
ip netns exec "$SRV" "$TOOLS/awg" setconf awg-srv "$TMP/server.conf"
ip -n "$SRV" addr add 100.90.0.1/16 dev awg-srv
ip -n "$SRV" link set awg-srv up

ip netns exec "$CLI" env \
  ANDVPN_AWG_TEST_CONF="$TMP/client.conf" \
  ANDVPN_AWG_TEST_BAD_CONF="$TMP/mismatch.conf" \
  "$TEST_BIN" --ignored --exact --nocapture "$TEST_NAME" | tee "$TMP/result.txt"
# A renamed test would otherwise "pass" by running nothing.
grep -q "1 passed" "$TMP/result.txt"
