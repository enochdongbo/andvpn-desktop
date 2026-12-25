# Shared by scripts/linux/test-ikev2.sh and scripts/macos/test-ikev2.sh.
# Needs TMP (a private folder) and ROOT (the repository).
SERVER_NAME=ikev2.test

# A throwaway root, an intermediate and a server certificate for SERVER_NAME,
# the shape of a public certificate.
make_certificates() {
  cat > "$TMP/ca.cnf" <<'CNF'
[req]
distinguished_name = name
prompt = no
[name]
CN = unused
[root]
basicConstraints = critical,CA:TRUE
keyUsage = critical,keyCertSign,cRLSign
subjectKeyIdentifier = hash
[intermediate]
basicConstraints = critical,CA:TRUE,pathlen:0
keyUsage = critical,keyCertSign,cRLSign
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid
[server]
basicConstraints = CA:FALSE
keyUsage = critical,digitalSignature,keyEncipherment
extendedKeyUsage = serverAuth
subjectAltName = DNS:ikev2.test
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid
CNF
  openssl req -x509 -newkey rsa:2048 -nodes -sha256 -days 2 -subj "/CN=AndVPN CI test root" \
    -config "$TMP/ca.cnf" -extensions root -keyout "$TMP/ca.key" -out "$TMP/ca.pem" 2>/dev/null
  openssl req -newkey rsa:2048 -nodes -subj "/CN=AndVPN CI test intermediate" \
    -keyout "$TMP/intermediate.key" -out "$TMP/intermediate.csr" 2>/dev/null
  openssl x509 -req -in "$TMP/intermediate.csr" -CA "$TMP/ca.pem" -CAkey "$TMP/ca.key" -CAcreateserial \
    -sha256 -days 2 -extfile "$TMP/ca.cnf" -extensions intermediate -out "$TMP/intermediate.pem" 2>/dev/null
  openssl req -newkey rsa:2048 -nodes -subj "/CN=$SERVER_NAME" \
    -keyout "$TMP/server.pk8" -out "$TMP/server.csr" 2>/dev/null
  openssl x509 -req -in "$TMP/server.csr" -CA "$TMP/intermediate.pem" -CAkey "$TMP/intermediate.key" \
    -CAcreateserial -sha256 -days 2 -extfile "$TMP/ca.cnf" -extensions server -out "$TMP/server.cer" 2>/dev/null
  openssl rsa -traditional -in "$TMP/server.pk8" -out "$TMP/server.key" 2>/dev/null ||
    openssl rsa -in "$TMP/server.pk8" -out "$TMP/server.key" 2>/dev/null
}

# A .mobileconfig as the site writes it. Usage: profile <password> <server id>
profile() {
  cat <<XML
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>AuthName</key>
  <string>device-1</string>
  <key>AuthPassword</key>
  <string>$1</string>
  <key>LocalIdentifier</key>
  <string>device-1</string>
  <key>RemoteAddress</key>
  <string>$SERVER_NAME</string>
  <key>RemoteIdentifier</key>
  <string>$2</string>
</dict></plist>
XML
}

write_profiles() {
  profile right "$SERVER_NAME" > "$TMP/good.mobileconfig"
  profile wrong "$SERVER_NAME" > "$TMP/bad-password.mobileconfig"
  profile right other.test > "$TMP/bad-name.mobileconfig"
}

# Before this computer trusts the test root, the helper must refuse the server.
expect_untrusted_refused() {
  local helper="$ROOT/src-tauri/engines/tunnel/andvpn-tunnel" said
  said="$("$helper" -type ikev2 -profile "$TMP/good.mobileconfig" -stop "$TMP/stop" 2>&1 || true)"
  echo "$said" | grep '^ERROR '
  echo "$said" | grep -q '^ERROR could not verify the server:.*certificate'
}

run_live_test() {
  local name="vpn::backend::unix_tunnel::tests::live_tunnel_through_bundled_helper"
  env ANDVPN_TUNNEL_TEST_TYPE=ikev2 ANDVPN_TUNNEL_TEST_PING=10.99.0.1 \
    ANDVPN_TUNNEL_TEST_PROFILE="$TMP/good.mobileconfig" \
    ANDVPN_TUNNEL_TEST_BAD_PASSWORD="$TMP/bad-password.mobileconfig" \
    ANDVPN_TUNNEL_TEST_BAD_NAME="$TMP/bad-name.mobileconfig" \
    "$1" --ignored --exact --nocapture "$name" | tee "$TMP/result.txt"
  # A renamed test would otherwise "pass" by running nothing.
  grep -q "1 passed" "$TMP/result.txt"
}
