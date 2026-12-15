#!/bin/sh
# The TLS of the mock push service (dev/mock-push/server.mjs): a throwaway CA and a certificate it signs for `mock-push` (and `localhost` and
# 127.0.0.1, so that a script on the host can read the deliveries with `curl --cacert`). The CA's key is deleted as soon as the certificate
# is signed, so the CA signs nothing else. The orchestrator trusts the CA (`SSL_CERT_FILE` in compose.yaml) and no other root; nothing outside
# this stack does. Dev only: every file is the stack's own and is made at the first `up` of an empty volume.
set -eu
dir=${1:-/tls}
if [ -s "$dir/ca.pem" ] && [ -s "$dir/server.pem" ] && [ -s "$dir/server-key.pem" ]; then
  echo "mock-push-init: the certificates are there already"
  exit 0
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -keyout "$work/ca-key.pem" \
  -subj "/CN=mock-push-dev-ca" -days 3650 \
  -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign,cRLSign" -out "$dir/ca.pem"
openssl req -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -keyout "$dir/server-key.pem" \
  -subj "/CN=mock-push" -out "$work/server.csr"
cat >"$work/server.ext" <<'EXT'
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature
extendedKeyUsage=serverAuth
subjectAltName=DNS:mock-push,DNS:localhost,IP:127.0.0.1
EXT
openssl x509 -req -in "$work/server.csr" -CA "$dir/ca.pem" -CAkey "$work/ca-key.pem" -CAserial "$work/ca.srl" -CAcreateserial \
  -days 3650 -extfile "$work/server.ext" -out "$dir/server.pem"
chmod 0444 "$dir/ca.pem" "$dir/server.pem" "$dir/server-key.pem"
echo "mock-push-init: made a CA and a certificate for mock-push in $dir"
