#!/bin/sh
# The leaf of the dev stack's orchestrator: a throwaway Ed25519 key and a self-signed certificate for it (ten years: the `files`
# source reads them again at two thirds of the leaf's life, and finds the same ones). Readable by the orchestrator's user
# (65532); the key is the stack's own and is never used for anything else.
set -eu
dir=${1:-/leaf}
if [ -s "$dir/key.pem" ] && [ -s "$dir/chain.pem" ]; then
  echo "leaf-init: a leaf is there already"
  exit 0
fi
openssl genpkey -algorithm ed25519 -out "$dir/key.pem"
openssl req -new -x509 -key "$dir/key.pem" -subj "/CN=orchestrator-dev" -days 3650 -out "$dir/chain.pem"
chmod 0444 "$dir/key.pem" "$dir/chain.pem"
echo "leaf-init: made a leaf in $dir"
