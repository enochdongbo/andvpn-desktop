#!/bin/bash
# Proves IKEv2 on a Mac: a strongSwan server in a Linux virtual machine on this
# Mac, the app's backend and bundled helper on macOS, a real sign-in and ping.
# Changes this machine's trusted certificates, hosts file and, while connected,
# its routes and DNS, so run it on a throwaway CI machine only.
# Usage (as root, after bundle-engines.sh):
#   IKEV2_SERVER=<server address> IKEV2_CERTS=<folder> test-ikev2.sh <cargo test binary>
# The certificates and the server are made before this: see the workflow.
set -euo pipefail
[ "${CI:-}" = "true" ] || { echo "Only for a throwaway CI machine." >&2; exit 1; }

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
TEST_BIN="${1:?usage: test-ikev2.sh <cargo test binary>}"
TMP="${IKEV2_CERTS:?}"
source "${ROOT}/scripts/ikev2-test/common.sh"

echo "${IKEV2_SERVER:?} $SERVER_NAME" >> /etc/hosts
write_profiles

expect_untrusted_refused
security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain "$TMP/ca.pem"
run_live_test "$TEST_BIN"
