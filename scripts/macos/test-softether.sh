#!/bin/bash
# Proves SoftEther on a Mac: a SoftEther server and the app's backend with the
# bundled helper on one machine. It shows the sign-in and a ping through the
# tunnel to the server's own virtual network, not traffic to another computer.
# Changes this machine's trusted certificates, hosts file and, while connected,
# its routes and DNS, so run it on a throwaway CI machine only.
# Usage (as root, after bundle-engines.sh and build-softether-test-server.sh):
#   SOFTETHER_DIR=<server folder> test-softether.sh <cargo test binary>
set -euo pipefail
[ "${CI:-}" = "true" ] || { echo "Only for a throwaway CI machine." >&2; exit 1; }

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
TEST_BIN="${1:?usage: test-softether.sh <cargo test binary>}"
TMP="$(mktemp -d)"
SERVER="${SOFTETHER_DIR:?set SOFTETHER_DIR to the folder with vpnserver and vpncmd}"
source "${ROOT}/scripts/softether-test/common.sh"

cleanup() {
  "$SERVER/vpnserver" stop >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap cleanup EXIT

"$SERVER/vpnserver" start
vpncmd() { "$SERVER/vpncmd" localhost /SERVER /PASSWORD:testadmin; }
for _ in $(seq 1 15); do
  "$SERVER/vpncmd" localhost /SERVER /CMD ServerPasswordSet testadmin >/dev/null 2>&1 && break
  sleep 2
done

make_certificates
set_up_server "$TMP/server.cer" "$TMP/server.key"

ADDRESS="$(ipconfig getifaddr en0)"
echo "$ADDRESS $SERVER_NAME" >> /etc/hosts
security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain "$TMP/ca.pem"

write_profiles "$ADDRESS"
run_live_test "$TEST_BIN"
