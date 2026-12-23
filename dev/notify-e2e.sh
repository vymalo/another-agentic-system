#!/usr/bin/env sh
# System-level test of a push notification, end to end (ADR 0077, docs/api/notifications-v1.md, issue #384 slice N8): a person registers the Web
# Push subscription of their browser, a thread of theirs waits for them or ends while they are away, and the orchestrator pushes to a push service
# over https. The push service is `mock-push` (dev/mock-push), which verifies the VAPID token and the aes128gcm body of each push, decrypts it with the
# device's test keypair and records what it got. The agent is `mock-coder` (dev/wiremock/agent): a message with the word `ask` makes it stop at
# input-required, any other ends with a pull request and `completed`.
#
#   dev/notify-e2e.sh
#
# Start the `app` profile first (the first build takes several minutes):
#
#   docker compose --profile app up -d --build --wait
#
# The stack gives `dev/orchestrator.yaml` a `push` section with `testOnly: true` and `testOnlyEgressAllow: [mock-push]` (ADR 0046, draft amendment):
# `mock-push` is on the compose network, so its name resolves to a private address, which the egress guard refuses for every other host.
#
# It prints one ok or FAIL line per check and exits 1 if any failed:
#   * the guard is as strict as ever at the registration: an `http` endpoint, a private address, a loopback name and a name the allowance does not
#     name (`localhost`) are 422 `invalid_endpoint`, while `https://mock-push:8443/...` is taken; the answer of listMyDevices holds no endpoint or key;
#   * the person has two devices, A and B (two test keypairs, each registered with the mock push service so that it can decrypt);
#   * AWAY: a thread (`mock-coder`, a message that asks) stops at input-required while no stream of the person is open: the mock got ONE push for
#     each device, every check of the mock passed (VAPID signature, audience, expiry, `k` the key `getConfig` tells the web; `aes128gcm`, TTL, Urgency
#     `high`, a Topic of 32 characters, a body padded to 256), and the plaintext is `{v, id, kind, thread, count}` and nothing else: `needs_you`, this
#     thread, count 1. Then GET /api/me/notifications/{id} (`getNotification`) answers `{id, kind, thread, count, at}` that match the push, and
#     another person's read is a 404;
#   * PRESENT: while device A holds a connect stream of that thread open (`deviceId`), the person's next message makes the agent ask again: device
#     B (the control: the person's other device) gets a second push, with a new id, and device A gets none;
#   * DONE: a thread that ends (a message that asks nothing) while the person is away pushes `done` or `pull_request` (count 1) to each device,
#     once per kind;
#   * with docker compose: the orchestrator's log has the warning that the test-only allowance is set, and holds no endpoint, key or payload.
# The devices are deleted at the end and on any exit.
#
# Environment (defaults match compose.yaml on one machine):
#   BASE_URL          http://127.0.0.1:${EDGE_PORT:-8080}, the compose `edge`
#   AUTH_EMAIL        notify@example.com, the person (dev/mock-oidc/users.json); OTHER_EMAIL: notify-other@example.com, who is not theirs
#   AGENT_ID          mock-coder
#   MOCK_PUSH_URL     https://127.0.0.1:${MOCK_PUSH_PORT:-8107}, where the host reaches the mock push service (the certificate names 127.0.0.1)
#   MOCK_PUSH_CA      the dev CA's file; unset, it is read from the `mock-push` container with docker compose
#   PUSH_HOST         mock-push:8443, the name the orchestrator reaches the push service by (the host of the endpoints registered)
#   TIMEOUT           60    seconds to wait for a push and for a run
#   REQUIRE_DOCKER    (unset)  1: a stack whose logs docker compose cannot show is a failure, as it is when CI or GITHUB_ACTIONS is set
#
# Needs curl, jq and node (it makes the test keypairs); docker compose for the CA and the checks of the logs. Verified by CI only, in
# .github/workflows/coder-e2e.yml (dev/e2e-all.sh runs it).
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(dirname "$here")
base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
email=${AUTH_EMAIL:-notify@example.com}
other_email=${OTHER_EMAIL:-notify-other@example.com}
agent=${AGENT_ID:-mock-coder}
mock=${MOCK_PUSH_URL:-https://127.0.0.1:${MOCK_PUSH_PORT:-8107}}
mock=${mock%/}
push_host=${PUSH_HOST:-mock-push:8443}
timeout=${TIMEOUT:-60}
# shellcheck disable=SC1091
. "$here/lib/rpc.sh"

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
note() { echo "skip $1"; }
finish() {
  if [ "$fail" -eq 0 ]; then echo "notify e2e passed"; else echo "notify e2e FAILED"; exit 1; fi
}
expect() { # expect DESCRIPTION ACTUAL EXPECTED
  if [ "$2" = "$3" ]; then ok "$1: $3"; else bad "$1: expected '$3', got '$2'"; fi
}

for tool in curl jq node; do
  command -v "$tool" >/dev/null 2>&1 || { echo "$tool is required and was not found" >&2; exit 2; }
done

tmp=$(mktemp -d)
device_a=""
device_b=""
stream_pid=""
# Whatever stops the script clears the stream, the devices and the files: a device holds a sealed address.
cleanup() {
  _rc=$?
  trap - EXIT
  [ -z "$stream_pid" ] || kill "$stream_pid" 2>/dev/null || true
  for _d in $device_a $device_b; do rpc deleteDevice deviceId="$_d" >/dev/null 2>&1 || true; done
  rm -rf "$tmp"
  exit "$_rc"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

docker_required() {
  [ "${REQUIRE_DOCKER:-}" = 1 ] && return 0
  [ -n "${GITHUB_ACTIONS:-}" ] && return 0
  case ${CI:-} in '' | 0 | false) return 1 ;; *) return 0 ;; esac
}
compose() { docker compose -f "$root/compose.yaml" --profile app "$@"; }
have_compose() { command -v docker >/dev/null 2>&1 && docker compose version >/dev/null 2>&1; }

unset OIDC_ROLES AUTH_BEARER
# shellcheck disable=SC2034 # read by dev/lib/rpc.sh, which sends it with every call
id_header=$(sh "$here/auth-header.sh" "$email") || { echo "no token for $email: is mock-oidc up, built with that user (dev/mock-oidc/users.json)?" >&2; exit 2; }
other_header=$(sh "$here/auth-header.sh" "$other_email") || { echo "no token for $other_email" >&2; exit 2; }

uuid() { python3 -c 'import os,time;m=time.time_ns()//1000000;print("%08x-%04x-7%03x-%04x-%012x"%(m>>16,m&65535,int.from_bytes(os.urandom(2),"big")&4095,32768|int.from_bytes(os.urandom(2),"big")&16383,int.from_bytes(os.urandom(6),"big")))' 2>/dev/null || { cat /proc/sys/kernel/random/uuid 2>/dev/null || uuidgen | tr 'A-F' 'a-f'; }; }

# --- the mock push service: its CA, and a call -------------------------------------------------------------------------
ca=${MOCK_PUSH_CA:-}
if [ -z "$ca" ]; then
  if have_compose && compose cp mock-push:/tls/ca.pem "$tmp/ca.pem" >/dev/null 2>&1; then
    ca=$tmp/ca.pem
  else
    echo "the CA of the mock push service is not known: set MOCK_PUSH_CA, or run this where docker compose can read it from the stack (docker compose --profile app up -d --wait)" >&2
    exit 2
  fi
fi
mock_call() { curl -sS --max-time 20 --noproxy '*' --cacert "$ca" "$@"; }
mock_call "$mock/healthz" >/dev/null 2>&1 || { echo "the mock push service does not answer at $mock: is this the app profile of compose.yaml?" >&2; exit 2; }
mock_call -X DELETE "$mock/__admin/deliveries" >/dev/null

case " $(rpc listAgents | jq -r '[.[].id] | join(" ")') " in
  *" $agent "*) ;;
  *) echo "the agent '$agent' is not listed by listAgents: is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
esac

# --- the test keypairs ---------------------------------------------------------------------------------------------------
# make_device NAME: a P-256 keypair and an authentication secret as a browser holds them, base64url, in $tmp/NAME.json.
make_device() {
  node -e '
    const { createECDH, randomBytes } = require("node:crypto");
    const e = createECDH("prime256v1");
    e.generateKeys();
    process.stdout.write(JSON.stringify({
      privateKey: Buffer.concat([Buffer.alloc(32), e.getPrivateKey()]).subarray(-32).toString("base64url"),
      p256dh: e.getPublicKey().toString("base64url"),
      auth: randomBytes(16).toString("base64url"),
    }));' >"$tmp/$1.json"
}

stamp=$(od -An -N6 -tx1 /dev/urandom 2>/dev/null | tr -d ' \n' || true)
[ -n "$stamp" ] || stamp=$(date +%s)$$
name_a="a-$stamp"
name_b="b-$stamp"
make_device "$name_a"
make_device "$name_b"

# --- what the web is told, and the guard at the registration ------------------------------------------------------------
vapid_key=$(rpc getConfig | jq -r '.notifications.vapidPublicKey // empty')
if [ -n "$vapid_key" ]; then ok "getConfig tells the web notifications.vapidPublicKey"; else bad "getConfig has no notifications.vapidPublicKey: does dev/orchestrator.yaml have its push section?"; finish; fi

registration() { # registration NAME ENDPOINT
  jq -n --arg endpoint "$2" --arg p256dh "$(jq -r .p256dh "$tmp/$1.json")" --arg auth "$(jq -r .auth "$tmp/$1.json")" --arg label "notify e2e $1" \
    '{channel: "webpush", platform: "web", label: $label, subscription: {endpoint: $endpoint, keys: {p256dh: $p256dh, auth: $auth}}}'
}

for endpoint in "http://$push_host/push/x" "https://127.0.0.1:8443/push/x" "https://10.0.0.5/push/x" "https://169.254.169.254/latest" "https://localhost/push/x"; do
  _body=$(registration "$name_a" "$endpoint")
  _status=$(RPC_BODY="$tmp/refused" rpc_http registerDevice body:="$_body")
  _code=$(rpc_error_code "$tmp/refused" 2>/dev/null || true)
  if [ "$_status" = 422 ] && [ "$_code" = invalid_endpoint ]; then ok "the guard still refuses $endpoint (422 invalid_endpoint)"; else bad "the guard let $endpoint through or said another word: HTTP $_status $_code"; fi
done

register() { # register NAME: the device's id; the mock is told its keys, so that it can decrypt
  _id=$(rpc registerDevice body:="$(registration "$1" "https://$push_host/push/$1")" | jq -r '.id // empty')
  [ -n "$_id" ] || { bad "registerDevice for $1 gave no id"; finish; }
  jq -n --slurpfile d "$tmp/$1.json" --arg k "$vapid_key" '{privateKey: $d[0].privateKey, authSecret: $d[0].auth, vapidPublicKey: $k}' |
    mock_call -X PUT --data-binary @- "$mock/__admin/subscriptions/$1" >/dev/null || { bad "the mock refused the keys of $1"; finish; }
  printf '%s' "$_id"
}
device_a=$(register "$name_a")
device_b=$(register "$name_b")
ok "two devices are registered: A ($device_a) and B ($device_b), endpoints https://$push_host/push/..."

devices=$(rpc listMyDevices)
case $devices in
  *"/push/"* | *"$push_host"* | *"$(jq -r .p256dh "$tmp/$name_a.json")"* | *"$(jq -r .auth "$tmp/$name_a.json")"*) bad "listMyDevices shows an endpoint or a key: $devices" ;;
  *) ok "listMyDevices shows no endpoint and no key" ;;
esac

# --- helpers of the scenario --------------------------------------------------------------------------------------------
run_message() { # run_message THREAD TEXT: one run (a message) to its end; prints the status
  _in=$(jq -n --arg thread "$1" --arg run "$(uuid)" --arg msg "$(uuid)" --arg text "$2" '{
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [{id: $msg, role: "user", content: $text}], forwardedProps: {}}')
  rpc_frames_code "$tmp/run.frames" -t "$timeout" runAgent agentId="$agent" body:="$_in" 2>"$tmp/err"
}

deliveries() { mock_call "$mock/__admin/deliveries?name=$1"; } # the recorded pushes of one device
# wait_pushes NAME N [THREAD]: until the mock has N pushes for NAME (of THREAD when given), within TIMEOUT seconds; prints them as JSON
wait_pushes() {
  _n=0
  while :; do
    _got=$(deliveries "$1" | jq -c --arg t "${3:-}" '[.[] | select($t == "" or .payload.thread == $t)]')
    [ "$(printf '%s' "$_got" | jq 'length')" -lt "$2" ] || break
    _n=$((_n + 1))
    [ "$_n" -lt $((timeout * 2)) ] || break
    sleep 0.5
  done
  printf '%s' "$_got"
}
count_pushes() { deliveries "$1" | jq --arg t "${2:-}" '[.[] | select($t == "" or .payload.thread == $t)] | length'; }

check_push() { # check_push WHAT JSON THREAD KIND_REGEX: one push, as the contract says
  _p=$2
  expect "$1: the mock's own checks (VAPID, headers, aes128gcm) passed" "$(printf '%s' "$_p" | jq -r '.ok')" true
  expect "$1: the payload has exactly v, id, kind, thread and count" "$(printf '%s' "$_p" | jq -c '.payload | keys')" '["count","id","kind","thread","v"]'
  expect "$1: v" "$(printf '%s' "$_p" | jq -r '.payload.v')" 1
  expect "$1: thread" "$(printf '%s' "$_p" | jq -r '.payload.thread')" "$3"
  if printf '%s' "$_p" | jq -e --arg re "$4" '.payload.kind | test($re)' >/dev/null; then ok "$1: kind $(printf '%s' "$_p" | jq -r '.payload.kind')"; else bad "$1: kind '$(printf '%s' "$_p" | jq -r '.payload.kind')' is not $4"; fi
  expect "$1: count" "$(printf '%s' "$_p" | jq -r '.payload.count')" 1
  if printf '%s' "$_p" | jq -e '.payload.id | test("^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")' >/dev/null; then ok "$1: id is a UUID"; else bad "$1: id is not a UUID"; fi
  expect "$1: the audience of the VAPID token is the push service's origin" "$(printf '%s' "$_p" | jq -r '.vapid.aud')" "https://$push_host"
  expect "$1: Content-Encoding" "$(printf '%s' "$_p" | jq -r '.headers.contentEncoding')" aes128gcm
  if printf '%s' "$_p" | jq -e '(.headers.ttl | tonumber) as $t | $t >= 1 and $t <= 86400 and (.headers.topic | length) == 32 and .body.paddedToBlock' >/dev/null; then ok "$1: TTL is 1 s to 24 h, the Topic has 32 characters and the body is padded to 256"; else bad "$1: TTL, Topic or padding: $(printf '%s' "$_p" | jq -c '{headers, body}')"; fi
}

# --- AWAY: the thread waits for the person, no stream open --------------------------------------------------------------
echo "== away: a thread asks the person a question while no stream of theirs is open"
thread=$(uuid)
status=$(run_message "$thread" "ask which branch to base this on $stamp")
expect "the run that asks answered" "$status" 200
push_a=$(wait_pushes "$name_a" 1 "$thread")
push_b=$(wait_pushes "$name_b" 1 "$thread")
expect "device A got one push for the thread" "$(printf '%s' "$push_a" | jq 'length')" 1
expect "device B got one push for the thread" "$(printf '%s' "$push_b" | jq 'length')" 1
if [ "$(printf '%s' "$push_a" | jq 'length')" -ge 1 ] && [ "$(printf '%s' "$push_b" | jq 'length')" -ge 1 ]; then
  first_a=$(printf '%s' "$push_a" | jq -c '.[0]')
  first_b=$(printf '%s' "$push_b" | jq -c '.[0]')
  check_push "device A" "$first_a" "$thread" '^needs_you$'
  check_push "device B" "$first_b" "$thread" '^needs_you$'
  expect "device A: Urgency of a wait" "$(printf '%s' "$first_a" | jq -r '.headers.urgency')" high
  note_id=$(printf '%s' "$first_b" | jq -r '.payload.id')
  # the notification, read back by its id (getNotification, GET /api/me/notifications/{id})
  _read=$(rpc getNotification notificationId="$note_id" || true)
  expect "getNotification: exactly id, kind, thread, count and at" "$(printf '%s' "$_read" | jq -c 'keys')" '["at","count","id","kind","thread"]'
  expect "getNotification: id" "$(printf '%s' "$_read" | jq -r '.id')" "$note_id"
  expect "getNotification: kind matches the push" "$(printf '%s' "$_read" | jq -r '.kind')" "$(printf '%s' "$first_b" | jq -r '.payload.kind')"
  expect "getNotification: thread matches the push" "$(printf '%s' "$_read" | jq -r '.thread')" "$thread"
  expect "getNotification: count matches the push" "$(printf '%s' "$_read" | jq -r '.count')" "$(printf '%s' "$first_b" | jq -r '.payload.count')"
  if printf '%s' "$_read" | jq -e '.at | test("^[0-9]{4}-[0-9]{2}-[0-9]{2}T")' >/dev/null; then ok "getNotification: at is an RFC 3339 time"; else bad "getNotification: at is not a time: $_read"; fi
  case $_read in *"which branch"* | *"$stamp"*) bad "getNotification holds words of the thread: $_read" ;; *) ok "getNotification holds no word of the thread" ;; esac
  _status=$(RPC_BODY="$tmp/other" rpc_http -H "$other_header" getNotification notificationId="$note_id")
  expect "another person reading that notification" "$_status" 404
  _status=$(RPC_BODY="$tmp/none" rpc_http getNotification notificationId="$(uuid)")
  expect "a notification that never was" "$_status" 404
fi

# --- PRESENT: device A shows the thread, device B does not --------------------------------------------------------------
echo "== present: device A holds the thread's connect stream open; the agent asks again"
(rpc_frames -t 50 connectThread threadId="$thread" deviceId="$device_a" >"$tmp/stream.frames" 2>/dev/null || true) &
stream_pid=$!
# the lease is taken as the stream opens; give the request a moment to arrive
sleep 3
status=$(run_message "$thread" "ask again which branch $stamp")
expect "the run that asks again answered" "$status" 200
push_b2=$(wait_pushes "$name_b" 2 "$thread")
expect "device B (the person's other device) got a second push for the thread" "$(printf '%s' "$push_b2" | jq 'length')" 2
if [ "$(printf '%s' "$push_b2" | jq 'length')" -ge 2 ]; then
  if [ "$(printf '%s' "$push_b2" | jq -r '.[0].payload.id')" != "$(printf '%s' "$push_b2" | jq -r '.[1].payload.id')" ]; then ok "the second push is a new notification (a new id)"; else bad "the second push repeats the first one's id"; fi
  expect "the second push says needs_you with count 1 (the first wait was answered)" "$(printf '%s' "$push_b2" | jq -c '.[1].payload | [.kind, .count]')" '["needs_you",1]'
fi
# B's push is the positive control: the dispatcher has judged both devices of that notification by now; give a slow row a moment all the same
sleep 3
expect "device A, which shows the thread, got no second push" "$(count_pushes "$name_a" "$thread")" 1
kill "$stream_pid" 2>/dev/null || true
stream_pid=""

# --- DONE: a thread ends while the person is away -----------------------------------------------------------------------
echo "== done: another thread ends while the person is away"
thread2=$(uuid)
status=$(run_message "$thread2" "write the release notes $stamp")
expect "the run that ends answered" "$status" 200
done_a=$(wait_pushes "$name_a" 1 "$thread2")
done_b=$(wait_pushes "$name_b" 1 "$thread2")
if [ "$(printf '%s' "$done_a" | jq 'length')" -ge 1 ]; then check_push "device A (end of a thread)" "$(printf '%s' "$done_a" | jq -c '.[0]')" "$thread2" '^(done|pull_request)$'; else bad "device A got no push for the thread that ended"; fi
if [ "$(printf '%s' "$done_b" | jq 'length')" -ge 1 ]; then
  check_push "device B (end of a thread)" "$(printf '%s' "$done_b" | jq -c '.[0]')" "$thread2" '^(done|pull_request)$'
  expect "device B: Urgency of an end" "$(printf '%s' "$done_b" | jq -r '.[0].headers.urgency')" normal
else bad "device B got no push for the thread that ended"; fi
sleep 3
# A pull request and the end of the job are two commits of the log, so each device may be told both; never one kind twice.
for _n in "$name_a" "$name_b"; do
  _kinds=$(deliveries "$_n" | jq -c --arg t "$thread2" '[.[] | select(.payload.thread == $t) | .payload.kind] | sort')
  if printf '%s' "$_kinds" | jq -e 'length >= 1 and length <= 2 and (. == (. | unique))' >/dev/null; then ok "the end of the thread was pushed once per kind to $_n: $_kinds"; else bad "the end of the thread was pushed to $_n as $_kinds"; fi
done
bad_pushes=$(mock_call "$mock/__admin/deliveries" | jq '[.[] | select(.ok | not)] | length')
expect "no push of this run failed a check of the mock" "$bad_pushes" 0

# --- the logs ---------------------------------------------------------------------------------------------------------------
if have_compose && compose logs --no-color orchestrator >"$tmp/logs.orchestrator" 2>&1; then
  if grep -q "push.webPush.testOnly is set" "$tmp/logs.orchestrator"; then ok "the orchestrator logged the warning that the test-only allowance is set"; else bad "the orchestrator's log has no warning that push.webPush.testOnly is set"; fi
  _leak=0
  for _s in "$stamp" "$(jq -r .p256dh "$tmp/$name_a.json")" "$(jq -r .auth "$tmp/$name_a.json")" "$(jq -r .p256dh "$tmp/$name_b.json")" "$(jq -r .auth "$tmp/$name_b.json")" "/push/$name_a" "/push/$name_b"; do
    if grep -qF -- "$_s" "$tmp/logs.orchestrator"; then _leak=1; echo "     the orchestrator's log holds '$_s'" >&2; fi
  done
  if [ "$_leak" = 0 ]; then ok "the orchestrator's log holds no endpoint, key, message word or payload of this run"; else bad "the orchestrator's log holds an endpoint, a key or a word of this run"; fi
elif docker_required; then
  bad "the log of the orchestrator cannot be read, and CI or REQUIRE_DOCKER=1 says it must be: the warning and the search for secrets were not made"
else
  note "the log of the orchestrator (the warning, and the search for an endpoint or a key): docker compose is not available here (CI=1 or REQUIRE_DOCKER=1 makes this a failure)"
fi

finish
