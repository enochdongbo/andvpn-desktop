#!/bin/bash
# Proves SoftEther on Linux: a real SoftEther server in a container, the app's
# backend and bundled helper on the host, a real sign-in and ping.
# Changes this machine's trusted certificates, hosts file and, while connected,
# its routes, so run it on a throwaway CI machine only.
# Usage (as root, after bundle-engines.sh):
#   test-softether.sh <cargo test binary> 4.38|4.44
set -euo pipefail
[ "${CI:-}" = "true" ] || { echo "Only for a throwaway CI machine." >&2; exit 1; }

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
TEST_BIN="$(readlink -f "${1:?usage: test-softether.sh <cargo test binary> <version>}")"
TMP="$(mktemp -d)"
source "${ROOT}/scripts/softether-test/common.sh"

cleanup() {
  docker rm -f softether >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap cleanup EXIT

case "${2:?server version}" in
  4.38)
    docker run -d --name softether --cap-add NET_ADMIN -e SPW=testadmin \
      siomiz/softethervpn:4.38 >/dev/null
    ;;
  4.44) # the newest stable release, from SoftEther itself
    mkdir "$TMP/release"
    curl --fail --location --silent --show-error --retry 3 --max-time 120 \
      "https://github.com/SoftEtherVPN/SoftEtherVPN_Stable/releases/download/v4.44-9807-rtm/softether-vpnserver-v4.44-9807-rtm-2025.04.16-linux-x64-64bit.tar.gz" |
      tar -xz -C "$TMP/release"
    make -C "$TMP/release/vpnserver" >/dev/null
    # It is linked here, so it must run on the same system release.
    release="$(. /etc/os-release && echo "$VERSION_ID")"
    docker run -d --name softether --cap-add NET_ADMIN \
      -v "$TMP/release/vpnserver:/usr/local/vpnserver" -w /usr/local/vpnserver \
      -e PATH=/usr/local/vpnserver:/usr/bin:/bin "ubuntu:$release" \
      sh -c './vpnserver start && sleep infinity' >/dev/null
    for _ in $(seq 1 15); do
      timeout 15 docker exec softether vpncmd localhost /SERVER \
        /CMD ServerPasswordSet testadmin >/dev/null && break
      sleep 2
    done
    ;;
  *) echo "Unknown version: $2" >&2; exit 1 ;;
esac

vpncmd() { timeout 30 docker exec -i softether vpncmd localhost /SERVER /PASSWORD:testadmin; }

make_certificates
docker cp "$TMP/server.cer" softether:/tmp/server.cer
docker cp "$TMP/server.key" softether:/tmp/server.key
set_up_server /tmp/server.cer /tmp/server.key

ADDRESS="$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' softether)"
echo "$ADDRESS $SERVER_NAME" >> /etc/hosts
cp "$TMP/ca.pem" /usr/local/share/ca-certificates/andvpn-ci-test.crt
update-ca-certificates >/dev/null

write_profiles "$ADDRESS"
run_live_test "$TEST_BIN"
