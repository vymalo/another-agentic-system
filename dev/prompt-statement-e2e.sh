#!/usr/bin/env sh
# shellcheck disable=SC2015 # every check is `cond && ok … || bad …`: ok only prints, so bad cannot follow a true cond
# System-level test of the prompt statement (ANR-1540, docs/api/prompt-statement-v1.md, ADR 0087): a signing client's message
# to an agent that lists `prompt-statement/v1` is signed by the orchestrator, the agent forwards the statement and the
# person's envelope on every model call as `Prompt-Statement` and `Prompt-User-Signature`, an agent whose card does not list
# the extension gets no metadata, and the statement is in no log line, frame or export.
#
#   dev/prompt-statement-e2e.sh
#
# Start the stack with the override that gives the coder `MODEL_AUTH=injector` behind the mock injector and builds the
# orchestrator with the test signer:
#
#   docker compose -f compose.yaml -f dev/compose.prompt-statement.yaml --profile app up -d --build --wait
#
# The script then restarts the orchestrator (only it) on a copy of its configuration with a `promptStatement` section: an
# Ed25519 key and a self-signed chain it generates, and `aud: http://mock-injector:8080`. It puts the stack's own
# configuration back, also when it fails. Needs `docker compose` and `openssl` (it exits 77 without them).
#
# It signs in as `prompt-signature@example.com` with `OIDC_AZP=dev-signing` (a signing client, `auth.signingClients` of
# dev/orchestrator.yaml), so every message must carry the person's envelope (`eyJhbGciOiJFUzI1NiJ9..c2ln`, the shape only:
# the orchestrator does not verify it).
#
# It prints one ok or FAIL line per check and exits 1 if any failed:
#   * the coder's model calls carry `Prompt-Statement` (a compact JWS whose payload names the person by their token's `sub`
#     — never their e-mail, ANR-1429 — the client, the thread, the agent, `src: chat`, the configured `aud` and a
#     `content_sha256`) and `Prompt-User-Signature` equal to the envelope;
#   * every model call of the run carries the same statement;
#   * `mock-coder`, whose card does not list the extension, gets no `A2A-Extensions` naming it and no metadata URI;
#   * the statement is in no orchestrator log line, in no frame of the run and in no export of the thread.
#
# Environment (defaults match compose.yaml on one machine):
#   BASE_URL          http://127.0.0.1:${EDGE_PORT:-8080}, the compose `edge` (ADR 0033)
#   MOCK_INJECTOR_URL http://127.0.0.1:${MOCK_INJECTOR_PORT:-8104}
#   MOCK_AGENT_URL    http://127.0.0.1:${MOCK_AGENT_PORT:-8081}
#   TIMEOUT           180    seconds to wait for a thread to stop

set -u
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)

base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
injector=${MOCK_INJECTOR_URL:-http://127.0.0.1:${MOCK_INJECTOR_PORT:-8104}}
injector=${injector%/}
mock=${MOCK_AGENT_URL:-http://127.0.0.1:${MOCK_AGENT_PORT:-8081}}
mock=${mock%/}
timeout=${TIMEOUT:-180}
aud=http://mock-injector:8080
envelope='eyJhbGciOiJFUzI1NiJ9..c2ln'

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
finish() {
  if [ "$fail" -eq 0 ]; then echo "prompt statement e2e passed"; else echo "prompt statement e2e FAILED"; exit 1; fi
}

for tool in docker openssl curl jq python3; do
  command -v "$tool" >/dev/null 2>&1 || { echo "SKIP  $tool is required here" >&2; exit 77; }
done
docker compose version >/dev/null 2>&1 || { echo "SKIP  docker compose is required here" >&2; exit 77; }

tmp=$(mktemp -d)
chmod a+rx "$tmp"
restart_needed=0

compose() { docker compose -f "$root/compose.yaml" -f "$root/dev/compose.prompt-statement.yaml" --profile app "$@"; }
compose_signing() { docker compose -f "$root/compose.yaml" -f "$root/dev/compose.prompt-statement.yaml" -f "$tmp/compose.signing.yaml" --profile app "$@"; }

cleanup() {
  status=$?
  trap - EXIT INT TERM
  if [ "$restart_needed" = 1 ]; then
    restart_needed=0
    compose up -d --no-build --no-deps --wait --wait-timeout 180 orchestrator >/dev/null 2>&1 ||
      echo "could not put the orchestrator back on its own configuration: run: docker compose -f compose.yaml -f dev/compose.prompt-statement.yaml --profile app up -d --no-build --no-deps orchestrator" >&2
  fi
  rm -rf "$tmp"
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

uuid() { python3 -c 'import os,time;m=time.time_ns()//1000000;print("%08x-%04x-7%03x-%04x-%012x"%(m>>16,m&65535,int.from_bytes(os.urandom(2),"big")&4095,32768|int.from_bytes(os.urandom(2),"big")&16383,int.from_bytes(os.urandom(6),"big")))'; }

expect() { # expect DESCRIPTION ACTUAL EXPECTED
  if [ "$2" = "$3" ]; then ok "$1"; else bad "$1: expected '$3', got '$2'"; fi
}

subject_of() { # subject_of EMAIL: the mock issuer's stable `sub` for an address (dev/mock-oidc/server.mjs, subjectOf)
  python3 -c 'import hashlib,sys;print("mock-"+hashlib.sha256(sys.argv[1].encode()).hexdigest()[:16])' "$1" 2>/dev/null ||
    { echo "subject_of: python3 is required" >&2; exit 2; }
}

api() { # api HEADER METHOD PATH: the body on stdout, non-zero when the status is not 2xx
  curl --fail-with-body -sS --max-time 60 -X "$2" "$base$3" -H "$1"
}

say() { # say AGENT THREAD HEADER: one run (a message with the envelope), to its end; the stream in $tmp/run.out
  _message=$(jq -n --arg id "$(uuid)" --arg text "hi" --arg envelope "$envelope" \
    '{id: $id, role: "user", content: $text, metadata: {"vymalo.promptSignature": $envelope}}')
  _input=$(jq -n --arg thread "$2" --arg run "$(uuid)" --argjson message "$_message" \
    '{threadId: $thread, runId: $run, state: {}, tools: [], context: [], messages: [$message], forwardedProps: {}}')
  curl -sS -N --max-time "$timeout" -o "$tmp/run.out" -w '%{http_code}' -X POST "$base/agui/agents/$1" -H "$3" \
    -H 'content-type: application/json' -H 'accept: text/event-stream' -d "$_input" 2>"$tmp/err" || true
}

wait_state() { # wait_state THREAD HEADER: the state it ends in, or the last one
  _deadline=$(( $(date +%s) + timeout ))
  _state=
  while :; do
    _state=$(api "$2" GET "/api/threads/$1" 2>/dev/null | jq -r '.state // empty' 2>/dev/null || true)
    case $_state in done | blocked | failed | cancelled) break ;; esac
    if [ "$(date +%s)" -ge "$_deadline" ]; then break; fi
    sleep 2
  done
  echo "$_state"
}

payload_of() { # payload_of JWS: the decoded JSON payload of a compact JWS
  python3 - "$1" <<'PY'
import base64, json, sys
part = sys.argv[1].split(".")[1]
print(json.dumps(json.loads(base64.urlsafe_b64decode(part + "=" * (-len(part) % 4)))))
PY
}

# --- the signer, and the orchestrator on a copy that has it ---------------------------------------------------------
if openssl genpkey -algorithm ed25519 -out "$tmp/signing-key.pem" 2>"$tmp/err"; then
  ok "an Ed25519 key"
else
  bad "no Ed25519 key: $(cat "$tmp/err")"
fi
if openssl req -new -x509 -key "$tmp/signing-key.pem" -out "$tmp/signing-chain.pem" -days 1 \
  -subj "/CN=mock-injector" 2>"$tmp/err"; then
  ok "a self-signed chain"
else
  bad "no chain: $(cat "$tmp/err")"
fi

cat >"$tmp/orchestrator.signing.yaml" <<EOF
# Generated by dev/prompt-statement-e2e.sh: the stack's configuration, plus the test signer (ANR-1540).
$(cat "$root/dev/orchestrator.yaml")
promptStatement:
  aud: $aud
  signer: static
  static:
    key: { file: signing-key.pem }
    chain: signing-chain.pem
EOF
chmod a+r "$tmp/orchestrator.signing.yaml" "$tmp/signing-key.pem" "$tmp/signing-chain.pem"
cat >"$tmp/compose.signing.yaml" <<EOF
# Generated by dev/prompt-statement-e2e.sh: the configuration with the signer, and the key and chain it reads.
services:
  orchestrator:
    volumes:
      - "$tmp/orchestrator.signing.yaml:/etc/orchestrator/config.yaml:ro"
      - "$tmp/signing-key.pem:/etc/orchestrator/signing-key.pem:ro"
      - "$tmp/signing-chain.pem:/etc/orchestrator/signing-chain.pem:ro"
EOF
restart_needed=1
if compose_signing up -d --no-build --no-deps --wait --wait-timeout 180 orchestrator >/dev/null 2>"$tmp/err"; then
  ok "the orchestrator restarted with promptStatement"
else
  bad "the orchestrator did not restart: $(tail -3 "$tmp/err")"
fi

# --- a signing client's message to the coder, which lists the extension ----------------------------------------------
curl -sS -o /dev/null -X DELETE "$injector/__journal" 2>/dev/null || true
header=$(OIDC_AZP=dev-signing sh "$here/auth-header.sh" prompt-signature@example.com)
thread=$(uuid)
code=$(say coder "$thread" "$header")
expect "coder: the run is accepted" "$code" "200"
# The mock coder may ask a question (`blocked`) instead of answering: either ends the run, and the statement is on the
# model call of either.
case "$(wait_state "$thread" "$header")" in
  done | blocked) ok "coder: the run ended" ;;
  *) bad "coder: the run ended '$(wait_state "$thread" "$header")', want done or blocked" ;;
esac

# --- what the injector saw ------------------------------------------------------------------------------------------
journal=$(curl -fsS --max-time 30 "$injector/__journal" 2>/dev/null || true)
calls=$(printf '%s' "$journal" | jq -r '[.requests[] | select(.url | contains("/chat/completions"))] | length' 2>/dev/null || echo 0)
if [ "$calls" -ge 1 ] 2>/dev/null; then ok "the coder made $calls model call(s) through the injector"; else bad "the injector saw no model call: $journal"; fi

statement=$(printf '%s' "$journal" | jq -r '[.requests[] | select(.url | contains("/chat/completions")) | .headers["prompt-statement"]] | first // empty' 2>/dev/null || true)
if [ -n "$statement" ]; then ok "the model call carries Prompt-Statement"; else bad "no Prompt-Statement header: $journal"; fi

with=$(printf '%s' "$journal" | jq -r '[.requests[] | select(.url | contains("/chat/completions")) | select(.headers["prompt-statement"] == null)] | length' 2>/dev/null || echo 0)
expect "every model call carries it" "$with" "0"

signature=$(printf '%s' "$journal" | jq -r '[.requests[] | select(.url | contains("/chat/completions")) | .headers["prompt-user-signature"]] | first // empty' 2>/dev/null || true)
expect "the model call carries the person's envelope" "$signature" "$envelope"

if [ -n "$statement" ]; then
  payload=$(payload_of "$statement" 2>/dev/null || true)
  # `agent` is the agent card's name, lower-cased (`Adam` -> `adam`), not the `agents.yaml` id.
  # `sub` is the credential's token subject, never the person's e-mail (ANR-1429): the mock issuer
  # gives every address an opaque one.
  for pair in "sub=$(subject_of prompt-signature@example.com)" "azp=dev-signing" "thread=$thread" "agent=adam" "src=chat" "aud=$aud"; do
    key=${pair%%=*} want=${pair#*=}
    got=$(printf '%s' "$payload" | jq -r --arg k "$key" '.[$k] // empty' 2>/dev/null || true)
    expect "the statement's $key" "$got" "$want"
  done
  # The hash is base64url of the 32 bytes, not hex.
  hash=$(printf '%s' "$payload" | jq -r '.content_sha256 // empty' 2>/dev/null || true)
  hash_bytes=$(python3 - "$hash" <<'PY2'
import base64, sys
try:
    print(len(base64.urlsafe_b64decode(sys.argv[1] + "=" * (-len(sys.argv[1]) % 4))))
except Exception:
    print(0)
PY2
)
  expect "the statement hashes the parts" "$hash_bytes" "32"
  expect "the statement has an expiry" "$(printf '%s' "$payload" | jq -r 'has("iat") and has("exp") and has("jti")' 2>/dev/null)" "true"
fi

# --- an agent whose card does not list the extension ----------------------------------------------------------------
before=$(curl -fsS --max-time 30 "$mock/__admin/requests" 2>/dev/null | jq -r '.requests | length' 2>/dev/null || echo 0)
code=$(say mock-coder "$(uuid)" "$header")
expect "mock-coder: the run is accepted" "$code" "200"
after=$(curl -fsS --max-time 30 "$mock/__admin/requests" 2>/dev/null | jq -r '.requests | length' 2>/dev/null || echo 0)
if [ "$after" -gt "$before" ] 2>/dev/null; then ok "mock-coder was asked"; else bad "mock-coder got no request"; fi
uri=https://agents.vymalo.com/a2a/extensions/prompt-statement/v1
named=$(curl -fsS --max-time 30 "$mock/__admin/requests" 2>/dev/null |
  jq -r --arg u "$uri" '[.requests[] | select((.request.headers["A2A-Extensions"] // "") | contains($u))] | length' 2>/dev/null || echo '?')
expect "an unlisted card is not sent the extension" "$named" "0"
meta=$(curl -fsS --max-time 30 "$mock/__admin/requests" 2>/dev/null |
  jq -r --arg u "$uri" '[.requests[] | .request.body | fromjson? // {} | select(.params.message.metadata[$u] != null)] | length' 2>/dev/null || echo '?')
expect "an unlisted card gets no metadata" "$meta" "0"

# --- the statement is in no log line, frame or export ---------------------------------------------------------------
if [ -n "$statement" ]; then
  logs=$(compose logs --no-color orchestrator 2>/dev/null | grep -c -F "$statement" || true)
  expect "no log line holds the statement" "$logs" "0"
  frames=$(grep -c -F "$statement" "$tmp/run.out" 2>/dev/null || true)
  expect "no frame holds the statement" "$frames" "0"
  export=$(api "$header" GET "/api/threads/$thread/export" 2>/dev/null || true)
  inexport=$(printf '%s' "$export" | grep -c -F "$statement" || true)
  expect "no export holds the statement" "$inexport" "0"
fi

finish
