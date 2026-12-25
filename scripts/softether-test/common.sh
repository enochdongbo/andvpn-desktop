# Shared by scripts/linux/test-softether.sh and scripts/macos/test-softether.sh.
# Needs TMP (a private folder) and a vpncmd() function that reaches the server.
SERVER_NAME=softether.test

# A throwaway authority and a server certificate for SERVER_NAME. SoftEther
# takes only RSA keys in the older "RSA PRIVATE KEY" form.
make_certificates() {
  # Its own settings file: some openssl builds add their defaults on top of
  # -addext, and a Mac rejects a certificate with an extension twice.
  cat > "$TMP/ca.cnf" <<'CNF'
[req]
distinguished_name = name
x509_extensions = authority
prompt = no
[name]
CN = AndVPN CI test authority
[authority]
basicConstraints = critical,CA:TRUE
keyUsage = critical,keyCertSign,cRLSign
subjectKeyIdentifier = hash
CNF
  openssl req -x509 -newkey rsa:2048 -nodes -sha256 -days 2 -config "$TMP/ca.cnf" \
    -keyout "$TMP/ca.key" -out "$TMP/ca.pem" 2>/dev/null
  openssl req -newkey rsa:2048 -nodes -subj "/CN=$SERVER_NAME" \
    -keyout "$TMP/server.pk8" -out "$TMP/server.csr" 2>/dev/null
  printf 'basicConstraints=CA:FALSE\nsubjectAltName=DNS:%s\nextendedKeyUsage=serverAuth\nkeyUsage=critical,digitalSignature,keyEncipherment\nsubjectKeyIdentifier=hash\nauthorityKeyIdentifier=keyid\n' \
    "$SERVER_NAME" > "$TMP/server.ext"
  openssl x509 -req -in "$TMP/server.csr" -CA "$TMP/ca.pem" -CAkey "$TMP/ca.key" \
    -CAcreateserial -sha256 -days 2 -extfile "$TMP/server.ext" -out "$TMP/server.cer" 2>/dev/null
  openssl rsa -traditional -in "$TMP/server.pk8" -out "$TMP/server.key" 2>/dev/null ||
    openssl rsa -in "$TMP/server.pk8" -out "$TMP/server.key" 2>/dev/null
}

# SSTP on, our certificate, one user in the DEFAULT hub, and SecureNAT, whose
# own address 192.168.30.1 is what the test pings through the tunnel.
# Usage: set_up_server <certificate path> <key path>, as the server sees them.
set_up_server() {
  local out
  for _ in 1 2 3 4 5 6 7 8; do
    out="$(printf '%s\n' "SstpEnable yes" "ServerCertSet /LOADCERT:$1 /LOADKEY:$2" \
      "Hub DEFAULT" "UserCreate device-1 /GROUP:none /REALNAME:none /NOTE:none" \
      "UserPasswordSet device-1 /PASSWORD:right" "SecureNatEnable" "UserGet device-1" "exit" |
      vpncmd 2>&1 || true)"
    if [[ "$out" == *"|device-1"* ]]; then
      return 0
    fi
    sleep 3
  done
  echo "Could not set up the SoftEther server:" >&2
  echo "$out" >&2
  return 1
}

# Profiles as the site writes them: a good one, a wrong password, and a server
# address the certificate was not issued for.
write_profiles() {
  local address="$1"
  profile() {
    printf 'declare root\n{\n\tstring Hostname %s\n\tuint Port 5555\n\tstring HubName DEFAULT\n\tstring Username device-1\n\tstring PlainPassword %s\n}\n' "$1" "$2"
  }
  profile "$SERVER_NAME" right > "$TMP/good.vpn"
  profile "$SERVER_NAME" wrong > "$TMP/bad-password.vpn"
  profile "$address" right > "$TMP/bad-name.vpn"
}

run_live_test() {
  local name="vpn::backend::unix_tunnel::tests::live_tunnel_through_bundled_helper"
  env ANDVPN_TUNNEL_TEST_TYPE=softether ANDVPN_TUNNEL_TEST_PING=192.168.30.1 \
    ANDVPN_TUNNEL_TEST_PROFILE="$TMP/good.vpn" \
    ANDVPN_TUNNEL_TEST_BAD_PASSWORD="$TMP/bad-password.vpn" \
    ANDVPN_TUNNEL_TEST_BAD_NAME="$TMP/bad-name.vpn" \
    "$1" --ignored --exact --nocapture "$name" | tee "$TMP/result.txt"
  # A renamed test would otherwise "pass" by running nothing.
  grep -q "1 passed" "$TMP/result.txt"
}
