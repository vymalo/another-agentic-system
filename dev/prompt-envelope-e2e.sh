#!/usr/bin/env sh
# System-level test of the person's prompt envelope (ADR 0123): the orchestrator signs nothing. A prompt from a **signing client**
# (a token whose `azp` is one of `auth.signingClients` of dev/orchestrator.yaml) carries the person's envelope in the header
# `Prompt-User-Signature`: an untagged COSE_Sign1 whose payload is
# `p = SHA-256(CBOR[agent, content_sha256, msg, props_sha256, thread])`. The orchestrator does no cryptography. It recomputes `p`
# from the request as it arrived, refuses a prompt that is not the one signed (403 `prompt_signature_invalid`), and sends the
# agent `{"user": <the envelope>, "binding": <the CBOR array of p, base64url>}` under `prompt-statement/v1`, both or neither.
#
#   dev/prompt-envelope-e2e.sh
#
# Start the `app` profile first:
#
#   docker compose --profile app up -d --build --wait
#
# The agent is `mock-coder` (dev/agents.yaml), the WireMock A2A mock of `dev/wiremock/agent`: its card lists `prompt-statement/v1`,
# it answers a message with a pull request and `completed`, and its request journal (`GET /__admin/requests`) holds what it was
# sent. The envelope's signature is a placeholder: nothing here verifies it (the verifier behind the model gateway does).
#
# It prints one ok or FAIL line per check and exits 1 if any failed:
#   * the two tokens: the mock issuer's dev-only `azp` extension (dev/auth-header.sh, `OIDC_AZP`) mints one whose `azp` is
#     `dev-signing`, the one client `auth.signingClients` names, and another whose `azp` is `dev-chat`; they are the same person;
#   * as the signing client, a run signed over its own message is accepted, the thread ends `done`, and the one message `mock-coder`
#     was sent carries `metadata["…/prompt-statement/v1"] = {user, binding}` where `user` is the envelope byte for byte, and
#     `binding` decodes to the CBOR array whose SHA-256 is the `p` the envelope signed; the extension is activated on the request;
#   * the envelope and the binding are in no export and in no AG-UI frame of the thread, live and replayed;
#   * a run with no envelope, one signed over other words, and the old carrier (`metadata["vymalo.promptSignature"]`) are each a
#     403 `prompt_signature_invalid`, with no thread written and nothing sent to `mock-coder`;
#   * the negative control, a token whose `azp` is `dev-chat` (not listed): an unsigned run is accepted and the agent is sent no
#     entry; a signed run is accepted and the agent is sent the same `{user, binding}`; an envelope over other words is dropped,
#     the run is accepted and the agent is sent no entry (never an envelope without its binding).
# It ends with the count of its ok and FAIL lines, and its exit status is 0 when every check passed.
#
# Environment (defaults match compose.yaml on one machine):
#   BASE_URL        http://127.0.0.1:${EDGE_PORT:-8080}, the compose `edge`: oauth2-proxy in front of the API (ADR 0033)
#   MOCK_AGENT_URL  http://127.0.0.1:${MOCK_AGENT_PORT:-8081}, where the admin API of the WireMock `mock-agent` is
#   TIMEOUT         120    seconds to wait for a thread to stop
#
# It signs in as `prompt-envelope@example.com`, a user no other scenario uses, and UNSETS `OIDC_ROLES`, `OIDC_AZP`, `OIDC_AUDIENCE`
# and `AUTH_BEARER` of your shell: any of them would change every token the script asks for. It EMPTIES the request journal of
# `mock-agent` first, so run it on a stack you are not in the middle of another scenario on. Needs curl, jq and python3 (the
# envelope is built there: CBOR by hand, SHA-256 and the RFC 8785 form of a plain string). Not run here yet: the stack needs Docker.
set -eu

base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
here=$(cd "$(dirname "$0")" && pwd)
email=prompt-envelope@example.com
agent="mock-coder"
ext="https://agents.vymalo.com/a2a/extensions/prompt-statement/v1"
mock=${MOCK_AGENT_URL:-http://127.0.0.1:${MOCK_AGENT_PORT:-8081}}
mock=${mock%/}
timeout=${TIMEOUT:-120}

pass=0
fail=0
ok() { pass=$((pass + 1)); echo "ok   $1"; }
bad() { fail=$((fail + 1)); echo "FAIL $1"; }
finish() {
  echo "$pass ok, $fail FAIL"
  if [ "$fail" -eq 0 ]; then echo "prompt envelope e2e passed"; else echo "prompt envelope e2e FAILED"; exit 1; fi
}
expect() { # expect DESCRIPTION ACTUAL EXPECTED
  if [ "$2" = "$3" ]; then ok "$1"; else bad "$1: expected '$3', got '$2'"; fi
}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

for tool in curl jq python3 base64; do
  command -v "$tool" >/dev/null 2>&1 || { echo "$tool is required and was not found" >&2; exit 2; }
done

uuid() { python3 -c 'import os,time;m=time.time_ns()//1000000;print("%08x-%04x-7%03x-%04x-%012x"%(m>>16,m&65535,int.from_bytes(os.urandom(2),"big")&4095,32768|int.from_bytes(os.urandom(2),"big")&16383,int.from_bytes(os.urandom(6),"big")))'; }

# envelope AGENT THREAD MSG TEXT: prints the envelope (a COSE_Sign1 of the profile, base64url) and, on a second line, the binding
# (the CBOR array whose hash is `p`, base64url), for a run whose one message `MSG` says TEXT and whose `forwardedProps` is `{}`.
# `p` = SHA-256(CBOR[agent, content_sha256, msg, props_sha256, thread]); each hash is the SHA-256 of the RFC 8785 form of the JSON
# as sent: a plain ASCII string's is its JSON form, and `{}`'s is `{}`.
envelope() {
  python3 -I - "$1" "$2" "$3" "$4" <<'PY'
import base64, hashlib, json, os, sys, time
agent, thread, msg, text = sys.argv[1:5]

def head(major, n):
    m = major << 5
    if n < 24: return bytes([m | n])
    if n < 256: return bytes([m | 24, n])
    if n < 65536: return bytes([m | 25]) + n.to_bytes(2, "big")
    return bytes([m | 26]) + n.to_bytes(4, "big")

def tstr(s): b = s.encode(); return head(3, len(b)) + b
def bstr(b): return head(2, len(b)) + b
def sha(b): return hashlib.sha256(b).digest()

content = sha(json.dumps(text, ensure_ascii=False, separators=(",", ":")).encode())
props = sha(b"{}")
binding = head(4, 5) + tstr(agent) + bstr(content) + tstr(msg) + bstr(props) + tstr(thread)
p = sha(binding)
protected = head(5, 2) + head(0, 4) + bstr(os.urandom(8)) + head(0, 15) + head(5, 2) + head(0, 6) + head(0, int(time.time())) + head(0, 7) + bstr(os.urandom(8))
cose = head(4, 4) + bstr(protected) + head(5, 0) + bstr(p) + bstr(os.urandom(64))
b64 = lambda b: base64.urlsafe_b64encode(b).rstrip(b"=").decode()
print(b64(cose))
print(b64(binding))
PY
}

# claims_of HEADER: the claims of the bearer token in HEADER, as JSON (a JWT's payload is base64url, unpadded).
claims_of() {
  _token=${1#Authorization: Bearer }
  _payload=$(printf '%s' "$_token" | cut -d. -f2 | tr '_-' '/+')
  case $((${#_payload} % 4)) in
    2) _payload="${_payload}==" ;;
    3) _payload="${_payload}=" ;;
  esac
  printf '%s' "$_payload" | base64 -d 2>/dev/null || true
}

reset_journal() {
  _code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 30 -X DELETE "$mock/__admin/requests" || true)
  if [ "$_code" = 200 ]; then ok "the journal of mock-coder is empty"; else bad "the journal of mock-coder could not be emptied: HTTP $_code at $mock"; fi
}

# sends TEXT: the A2A `SendStreamingMessage` requests of the journal whose text holds TEXT, one JSON object per line (the request
# body, parsed), or `unreadable`.
sends() {
  curl -fsS --max-time 30 "$mock/__admin/requests" 2>/dev/null | jq -c --arg t "$1" '
    .requests[] | .request.body | fromjson? // empty
    | select(.method == "SendStreamingMessage"
             and ([.params.message.parts[]?.text // ""] | join(" ") | contains($t)))' 2>/dev/null || echo unreadable
}

# entry_of TEXT: the prompt-statement entry of the one message that holds TEXT, as compact JSON, `none` when it has no entry, and
# `count:N` when N is not one.
entry_of() {
  _all=$(sends "$1")
  _n=$(printf '%s\n' "$_all" | grep -c . || true)
  if [ "$_n" != 1 ]; then echo "count:$_n"; return 0; fi
  printf '%s' "$_all" | jq -c --arg ext "$ext" '.params.message.metadata[$ext] // "none"'
}

# run_agui HEADER THREAD MSG TEXT ENVELOPE [METADATA-CARRIER]: one run (one message) to its end, or its refusal. Prints the HTTP
# status; the stream, or the problem, is $tmp/run.out. An empty ENVELOPE sends no `Prompt-User-Signature`; a sixth word `metadata`
# sends it the way the old carrier did, in the message's metadata.
run_agui() {
  _message=$(jq -n --arg id "$3" --arg text "$4" '{id: $id, role: "user", content: $text}')
  if [ "${6:-}" = metadata ]; then
    _message=$(printf '%s' "$_message" | jq --arg e "$5" '. + {metadata: {"vymalo.promptSignature": $e}}')
  fi
  _input=$(jq -n --arg thread "$2" --arg run "$(uuid)" --argjson message "$_message" '{
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [$message], forwardedProps: {}}')
  if [ -n "$5" ] && [ "${6:-}" != metadata ]; then
    curl -sS -N --max-time "$timeout" -o "$tmp/run.out" -w '%{http_code}' -X POST "$base/agui/agents/$agent" -H "$1" \
      -H "Prompt-User-Signature: $5" -H 'content-type: application/json' -H 'accept: text/event-stream' -d "$_input" 2>"$tmp/err" || true
  else
    curl -sS -N --max-time "$timeout" -o "$tmp/run.out" -w '%{http_code}' -X POST "$base/agui/agents/$agent" -H "$1" \
      -H 'content-type: application/json' -H 'accept: text/event-stream' -d "$_input" 2>"$tmp/err" || true
  fi
}

problem() { jq -r "$1 // empty" "$tmp/run.out" 2>/dev/null || true; }
status_of() { curl -sS --max-time 60 -o /dev/null -w '%{http_code}' -H "$1" "$base$2"; }
get() { curl --fail-with-body -sS --max-time 60 -H "$1" "$base$2"; }

wait_state() { # wait_state THREAD HEADER: waits for the thread to stop and prints the state it ended in
  _deadline=$(( $(date +%s) + timeout ))
  _state=
  while :; do
    _state=$(get "$2" "/api/threads/$1" 2>/dev/null | jq -r '.state // empty' 2>/dev/null || true)
    case $_state in done | blocked | failed | cancelled) echo "$_state"; return 0 ;; esac
    if [ "$(date +%s)" -ge "$_deadline" ]; then echo "${_state:-unknown}"; return 0; fi
    sleep 2
  done
}

frames() { # frames THREAD HEADER FILE: the thread's AG-UI events, replayed from the start, as one JSON array in FILE
  curl -sS --max-time 60 -H "$2" -H 'accept: text/event-stream' "$base/agui/threads/$1/connect?mode=run" 2>/dev/null |
    sed -n 's/^data: *//p' | jq -s '.' >"$3" 2>/dev/null || echo '[]' >"$3"
}

# --- who, and the two tokens -------------------------------------------------------------------------------------------
unset OIDC_ROLES OIDC_AZP OIDC_AUDIENCE AUTH_BEARER
no_token() {
  echo "the mock issuer gave no token for $1 (is mock-oidc up? OIDC_URL=${OIDC_URL:-http://127.0.0.1:${MOCK_OIDC_PORT:-8099}})" >&2
  exit 2
}
signing=$(OIDC_AZP=dev-signing sh "$here/auth-header.sh" "$email") || no_token "the signing client"
control=$(OIDC_AZP=dev-chat sh "$here/auth-header.sh" "$email") || no_token "the negative control"
expect "the token the script signs with says azp dev-signing, the one client auth.signingClients names" \
  "$(claims_of "$signing" | jq -r '.azp // "-"')" "dev-signing"
expect "the control's token says azp dev-chat, which the list does not name" \
  "$(claims_of "$control" | jq -r '.azp // "-"')" "dev-chat"
expect "both tokens are the same person: only the azp changes" \
  "$(claims_of "$signing" | jq -r '.sub // "-"')" "$(claims_of "$control" | jq -r '.sub // "-"')"

reset_journal

# --- a signing client's run signed over its own message ----------------------------------------------------------------
echo "== a signing client (azp dev-signing), signed"
nonce="signed-$(uuid)"
text="add a health endpoint ($nonce)"
thread=$(uuid)
msg=$(uuid)
envelope "$agent" "$thread" "$msg" "$text" >"$tmp/env.txt"
env=$(sed -n 1p "$tmp/env.txt")
binding=$(sed -n 2p "$tmp/env.txt")
code=$(run_agui "$signing" "$thread" "$msg" "$text" "$env")
expect "a run signed over its own message is accepted" "$code" "200"
expect "the thread ends done" "$(wait_state "$thread" "$signing")" "done"
entry=$(entry_of "$nonce")
expect "mock-coder was sent the envelope byte for byte as user" "$(printf '%s' "$entry" | jq -r '.user // "-"')" "$env"
expect "mock-coder was sent the binding the orchestrator recomputed" "$(printf '%s' "$entry" | jq -r '.binding // "-"')" "$binding"
expect "the entry has these two members and no other" "$(printf '%s' "$entry" | jq -r 'keys | join(",")')" "binding,user"
# the binding is the preimage of the `p` the envelope signed: the envelope's payload is the 32 bytes after its empty unprotected map
payload=$(printf '%s' "$env" | python3 -I -c '
import base64, sys
s = sys.stdin.read().strip(); b = base64.urlsafe_b64decode(s + "=" * (-len(s) % 4))
i = b.index(b"\xa0\x58\x20") + 3
print(b[i:i + 32].hex())')
sent_binding_hash=$(printf '%s' "$entry" | jq -r '.binding // ""' | python3 -I -c '
import base64, hashlib, sys
s = sys.stdin.read().strip(); print(hashlib.sha256(base64.urlsafe_b64decode(s + "=" * (-len(s) % 4))).hexdigest())')
expect "SHA-256 of the binding is the p the envelope signed" "$sent_binding_hash" "$payload"
expect "the extension is activated on the request" \
  "$(curl -fsS --max-time 30 "$mock/__admin/requests" | jq -r --arg ext "$ext" --arg t "$nonce" '
     [.requests[] | select((.request.body | contains($t)) and ((.request.headers // {}) | to_entries | map(select((.key | ascii_downcase) == "a2a-extensions") | .value | tostring | contains($ext)) | any))] | length')" "1"
get "$signing" "/api/threads/$thread/export" >"$tmp/export.json" 2>/dev/null || echo '{"events":[]}' >"$tmp/export.json"
expect "the export holds the message (the checks below are not of an empty file)" \
  "$(jq -r --arg t "$nonce" '[.events[] | select(.kind == "user_message" and ((.data.text // "") | contains($t)))] | length' "$tmp/export.json" 2>/dev/null || echo unreadable)" "1"
expect "the envelope is in no export" "$(grep -c -F "$env" "$tmp/export.json" || true)" "0"
expect "the binding is in no export" "$(grep -c -F "$binding" "$tmp/export.json" || true)" "0"
expect "the envelope and the binding are in none of the run's own frames" "$(grep -c -F -e "$env" -e "$binding" "$tmp/run.out" || true)" "0"
frames "$thread" "$signing" "$tmp/frames.json"
expect "the replay holds the message (the checks below are not of an empty stream)" \
  "$(grep -q -F "$nonce" "$tmp/frames.json" && echo yes || echo no)" "yes"
expect "the envelope and the binding are in no replayed frame" "$(grep -c -F -e "$env" -e "$binding" "$tmp/frames.json" || true)" "0"

# --- a signing client's refused prompts ---------------------------------------------------------------------------------
echo "== a signing client (azp dev-signing), refused"
refused="refused-$(uuid)"
text="add a health endpoint ($refused)"
check_refused() { # check_refused WHAT CODE THREAD
  expect "$1 is a 403" "$2" "403"
  expect "  its code is prompt_signature_invalid ($1)" "$(problem .code)" "prompt_signature_invalid"
  expect "  its reason is invalid ($1)" "$(problem .reason)" "invalid"
  expect "  no thread was written ($1)" "$(status_of "$signing" "/api/threads/$3")" "404"
}
thread=$(uuid); msg=$(uuid)
check_refused "a run with no envelope" "$(run_agui "$signing" "$thread" "$msg" "$text" "")" "$thread"
thread=$(uuid); msg=$(uuid)
envelope "$agent" "$thread" "$msg" "add a health endpoint (some other words)" >"$tmp/other.txt"
check_refused "a run signed over other words" "$(run_agui "$signing" "$thread" "$msg" "$text" "$(sed -n 1p "$tmp/other.txt")")" "$thread"
thread=$(uuid); msg=$(uuid)
envelope "$agent" "$thread" "$msg" "$text" >"$tmp/own.txt"
check_refused "a run with the envelope in the old carrier (the message's metadata)" \
  "$(run_agui "$signing" "$thread" "$msg" "$text" "$(sed -n 1p "$tmp/own.txt")" metadata)" "$thread"
expect "mock-coder was sent none of the refused prompts" "$(sends "$refused" | grep -c . || true)" "0"

# --- the negative control: a client the list does not name --------------------------------------------------------------
echo "== a client that is not a signing client (azp dev-chat)"
nonce="control-$(uuid)"
text="add a health endpoint ($nonce)"
thread=$(uuid); msg=$(uuid)
expect "an unsigned run is accepted" "$(run_agui "$control" "$thread" "$msg" "$text" "")" "200"
expect "its thread ends done" "$(wait_state "$thread" "$control")" "done"
expect "mock-coder is sent no entry for it" "$(entry_of "$nonce")" '"none"'

nonce="control-signed-$(uuid)"
text="add a health endpoint ($nonce)"
thread=$(uuid); msg=$(uuid)
envelope "$agent" "$thread" "$msg" "$text" >"$tmp/own.txt"
expect "a signed run is accepted" "$(run_agui "$control" "$thread" "$msg" "$text" "$(sed -n 1p "$tmp/own.txt")")" "200"
expect "its thread ends done" "$(wait_state "$thread" "$control")" "done"
expect "mock-coder is sent the same {user, binding}" "$(entry_of "$nonce")" \
  "$(jq -cn --arg u "$(sed -n 1p "$tmp/own.txt")" --arg b "$(sed -n 2p "$tmp/own.txt")" '{user: $u, binding: $b}')"

nonce="control-other-$(uuid)"
text="add a health endpoint ($nonce)"
thread=$(uuid); msg=$(uuid)
envelope "$agent" "$thread" "$msg" "add a health endpoint (some other words)" >"$tmp/other.txt"
expect "a run signed over other words is accepted" "$(run_agui "$control" "$thread" "$msg" "$text" "$(sed -n 1p "$tmp/other.txt")")" "200"
expect "its thread ends done" "$(wait_state "$thread" "$control")" "done"
expect "mock-coder is sent no entry: an envelope never goes without its binding" "$(entry_of "$nonce")" '"none"'

finish
