#!/bin/bash
# Turns a throwaway Ubuntu machine or container into a strongSwan IKEv2 server
# set up like ours: a certificate for the server's name, with its intermediate
# but not the root, and a username and password (EAP-MSCHAPv2) for the client.
# Usage (as root, inside that machine): server.sh <folder with the certificates>
set -euo pipefail
CERTS="${1:?usage: server.sh <certificate folder>}"

export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq strongswan strongswan-starter libcharon-extra-plugins \
  libstrongswan-extra-plugins iproute2 >/dev/null

install -m 644 "$CERTS/server.cer" /etc/ipsec.d/certs/server.pem
install -m 644 "$CERTS/intermediate.pem" /etc/ipsec.d/cacerts/intermediate.pem
install -m 600 "$CERTS/server.key" /etc/ipsec.d/private/server.key

cat > /etc/ipsec.conf <<'CONF'
config setup

conn ikev2-vpn
  auto=add
  keyexchange=ikev2
  fragmentation=yes
  forceencaps=yes
  rekey=no
  left=%any
  leftid=@ikev2.test
  leftcert=server.pem
  leftsendcert=always
  leftsubnet=0.0.0.0/0
  right=%any
  rightid=%any
  rightauth=eap-mschapv2
  eap_identity=%identity
  rightsourceip=10.10.10.0/24
  rightdns=10.99.0.1
  ike=aes256gcm16-sha256-modp2048,aes256-sha256-modp2048!
  esp=aes256gcm16,aes256-sha256!
CONF
printf ': RSA server.key\ndevice-1 : EAP "right"\n' > /etc/ipsec.secrets

# An address only the tunnel leads to, for the client to ping.
ip addr add 10.99.0.1/32 dev lo 2>/dev/null || true
ipsec restart
for _ in $(seq 1 20); do
  ipsec statusall 2>/dev/null | grep -q ikev2-vpn && exit 0
  sleep 1
done
echo "strongSwan did not load the connection:" >&2
ipsec statusall >&2 || true
exit 1
