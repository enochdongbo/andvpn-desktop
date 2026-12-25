#!/bin/bash
# Proves IKEv2 on Linux: a strongSwan server in a container, the app's backend
# and bundled helper on the host, a real sign-in and ping.
# Changes this machine's trusted certificates, hosts file and, while connected,
# its routes, so run it on a throwaway CI machine only.
# Usage (as root, after bundle-engines.sh): test-ikev2.sh <cargo test binary>
set -euo pipefail
[ "${CI:-}" = "true" ] || { echo "Only for a throwaway CI machine." >&2; exit 1; }

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
TEST_BIN="$(readlink -f "${1:?usage: test-ikev2.sh <cargo test binary>}")"
TMP="$(mktemp -d)"
source "${ROOT}/scripts/ikev2-test/common.sh"

cleanup() {
  status=$?
  [ $status -eq 0 ] || docker exec ikev2 sh -c 'ipsec statusall; cat /var/log/syslog | tail -60' 2>&1 || true
  docker rm -f ikev2 >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap cleanup EXIT

make_certificates
modprobe -a esp4 xfrm_user 2>/dev/null || true
docker run -d --name ikev2 --cap-add NET_ADMIN -v "$TMP:/certs:ro" \
  -v "$ROOT/scripts/ikev2-test/server.sh:/server.sh:ro" ubuntu:24.04 sleep infinity >/dev/null
docker exec ikev2 bash /server.sh /certs

ADDRESS="$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' ikev2)"
echo "$ADDRESS $SERVER_NAME" >> /etc/hosts
write_profiles

expect_untrusted_refused
cp "$TMP/ca.pem" /usr/local/share/ca-certificates/andvpn-ci-ikev2.crt
update-ca-certificates >/dev/null
run_live_test "$TEST_BIN"
