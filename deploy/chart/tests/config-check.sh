#!/usr/bin/env sh
# The chart's rendered configuration passes the binary's own `--check` (ANR-959, docs/api/config.md).
#
# `render-check.sh` proves what the chart renders; this proves that what it renders is a file the
# orchestrator accepts: the `config.yaml` and `agents.yaml` of the ConfigMap are written out, every
# `{ file: … }` of the deployment's Secret volume is pointed at a dummy file of the right shape, the
# agents' `tokenEnv` variables are set to dummy bearers, and the binary loads it, resolves the
# references and prints every error — exit 0, or 78 with the list.
#
#   ORCH_BIN=./orchestrator/target/debug/orchestrator sh deploy/chart/tests/config-check.sh
#
# Needs `helm` and the binary (`cargo build -p orchestrator`); it exits 77 without either, so a
# workflow without a Rust toolchain (deploy.yml) skips it rather than fails.
set -u
here=$(cd "$(dirname "$0")" && pwd)
chart="$here/.."

bin=${ORCH_BIN:-}
[ -n "$bin" ] && [ -x "$bin" ] || { echo "SKIP  ORCH_BIN is not set or not executable" >&2; exit 77; }
command -v helm >/dev/null 2>&1 || { echo "SKIP  helm is required here" >&2; exit 77; }

base=$(mktemp)
tmp=$(mktemp -d)
out=$(mktemp)
trap 'rm -f "$base" "$out"; rm -rf "$tmp"' EXIT

# The fixture `render-check.sh` uses: the netcup values, with mobile links off so the render needs no
# app identities.
cp "$chart/examples/netcup.values.yaml" "$base"
printf '\nmobileAppLinks:\n  enabled: false\n' >> "$base"
helm template another-agentic-system "$chart" --namespace another-agentic-system -f "$base" \
  --kube-version 1.37.0 > "$out" || { echo "FAIL the chart did not render"; exit 1; }

# The ConfigMap's two documents, with the four spaces of the block scalar removed.
config_of() { # config_of <key> <file>
  awk -v k="  $1: |" '
    $0 == k { on = 1; next }
    on && (/^  [^ ]/ || /^---/) { on = 0 }
    on { sub(/^    /, ""); print }' "$out" > "$2"
}
config_of config.yaml "$tmp/config.yaml"
config_of agents.yaml "$tmp/agents.yaml"
[ -s "$tmp/config.yaml" ] || { echo "FAIL the ConfigMap has no config.yaml"; exit 1; }
[ -s "$tmp/agents.yaml" ] || { echo "FAIL the ConfigMap has no agents.yaml"; exit 1; }

# The Secret volume's files, as dummies of the shape each key must have. The paths are the
# deployment's (`/run/secrets/…`), which a test may not write: the config is rewritten to this
# directory instead, so what is checked is the file's own rules, not a mount.
mkdir -p "$tmp/secrets/db" "$tmp/secrets/orchestrator"
printf 'postgresql://check:check@db.example.invalid:5432/orchestrator\n' > "$tmp/secrets/db/uri"
printf 'sk-check-0123456789abcdef0123456789abcdef\n' > "$tmp/secrets/orchestrator/model-api-key"
printf 'check-thread-tools-secret-0123456789abcdef\n' > "$tmp/secrets/orchestrator/thread-tools-secret"
for f in "$tmp"/secrets/db/uri "$tmp"/secrets/orchestrator/model-api-key "$tmp"/secrets/orchestrator/thread-tools-secret; do
  sed -i "s|{ file: /run/secrets/${f#"$tmp"/secrets/} }|{ file: $f }|g" "$tmp/config.yaml"
done
# A path the sed above did not know is a key this script must learn: fail loudly rather than let
# `--check` fail on a missing file the chart would mount.
left=$(grep -o '{ file: [^}]* }' "$tmp/config.yaml" | grep -v "$tmp" || true)
[ -z "$left" ] || { echo "FAIL the rendered configuration names a file this check does not provide:"; echo "$left"; exit 1; }

# The agents' bearers: their `tokenEnv` names, as the deployment's env sets them.
CODER_A2A_TOKEN=check-coder-token-0123456789abcdef0123456789
CHAT_A2A_TOKEN=check-chat-token-0123456789abcdef0123456789
export CODER_A2A_TOKEN CHAT_A2A_TOKEN

if "$bin" --check --config "$tmp/config.yaml"; then
  echo "ok   the chart's rendered configuration passes --check"
else
  echo "FAIL the chart's rendered configuration does not pass --check"
  exit 1
fi
