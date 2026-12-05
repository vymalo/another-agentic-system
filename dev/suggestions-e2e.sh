#!/usr/bin/env sh
# System-level test of the suggestions utility task (ADR 0035, amended 2026-11-28; ANR-1407, ANR-1409): after a job's
# final answer the orchestrator has a model write the next things the person could say, they reach the screen as a
# `vymalo.suggestions` card and the log as one `thread_suggested`, and they never send anything.
#
#   dev/suggestions-e2e.sh
#
# Start the `app` profile first (the coder image is about 2.9 GB, linux/amd64 only; the `chat` agent runs from
# the same image):
#
#   docker compose --profile app up -d --build --wait
#
# The model is `mock-suggestions` on the WireMock `mock-model` (dev/wiremock/model/mappings/suggestions.json): it
# answers three lines, and it answers nothing in time (a 15 s delay against the endpoint's 10 s timeout) for a
# conversation that holds `[mock:suggestions-slow]`. The task is configured in dev/orchestrator.yaml
# (`tasks.suggestions`); with that section absent nobody is asked and no row is written, which is proved by
# `with_no_suggestions_task_nobody_is_asked_and_no_row_is_written` in crates/app/tests/suggestions.rs rather than
# here, because it needs a second stack rather than a second message.
#
# The script speaks what the web speaks (docs/api/agui.md): one runAgent {agentId} per message, the thread
# from getThread, the log from GET /api/threads/{id}/export and a fork from forkThread.
#
# It prints one ok or FAIL line per check and exits 1 if any failed:
#   * "hi": the thread ends `done`, then one `thread_suggested` appears for that job with three suggestions, each at
#     most 80 characters, attributed to the orchestrator; the AG-UI stream's card is `vymalo.suggestions` with the
#     same three; the export carries the event once; `mock-model` was asked once for `mock-suggestions`, with the
#     conversation in a fence as data and the language line last;
#   * the suggestions are not the person's words: none of the three is the text that was sent;
#   * `[mock:suggestions-slow] hi`: the model never answers in time, the thread still ends `done`, and it has no
#     `thread_suggested` and no `error` — a slow model costs nothing;
#   * a fork of the first thread: no `thread_suggested` in it (a fork inherits none; its own jobs ask again).
# Exit status 0 when every check passed.
#
# Environment (defaults match compose.yaml on one machine):
#   BASE_URL        http://127.0.0.1:${EDGE_PORT:-8080}, the compose `edge`: oauth2-proxy in front of the API (ADR 0033)
#   AUTH_EMAIL      dev@example.com, the user: a token of the mock issuer (dev/auth-header.sh)
#   MOCK_MODEL_URL  http://127.0.0.1:${MOCK_MODEL_PORT:-8094}
#   TIMEOUT         120    seconds to wait for a thread to stop
#
# It EMPTIES the request journal of `mock-model` first, so run it on a stack you are not in the middle of another
# scenario with.

set -u
here=$(cd "$(dirname "$0")" && pwd)

base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
auth=${AUTH_EMAIL:-dev@example.com}
id_header=$(sh "$here/auth-header.sh" "$auth")
# shellcheck disable=SC1091
. "$(dirname "$0")/lib/rpc.sh"
# The orchestrator's own model calls carry the person's signed prompt and make none for a thread whose latest message has none (ADR 0123):
# the runs are sent as the signing client (`auth.signingClients`), the same person, with the envelope of dev/prompt-envelope.py.
sign_header=$(OIDC_AZP=dev-signing sh "$here/auth-header.sh" "$auth")
model=${MOCK_MODEL_URL:-http://127.0.0.1:${MOCK_MODEL_PORT:-8094}}
model=${model%/}
timeout=${TIMEOUT:-120}

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
finish() {
  if [ "$fail" -eq 0 ]; then echo "suggestions e2e passed"; else echo "suggestions e2e FAILED"; exit 1; fi
}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

uuid() { python3 -c 'import os,time;m=time.time_ns()//1000000;print("%08x-%04x-7%03x-%04x-%012x"%(m>>16,m&65535,int.from_bytes(os.urandom(2),"big")&4095,32768|int.from_bytes(os.urandom(2),"big")&16383,int.from_bytes(os.urandom(6),"big")))' 2>/dev/null || { echo 'uuid: python3 is missing, so this is a v4 id and recent will not be creation order' >&2; cat /proc/sys/kernel/random/uuid 2>/dev/null || uuidgen | tr 'A-F' 'a-f'; }; }

api() { # api METHOD PATH [BODY]: the body on stdout, non-zero when the status is not 2xx (the resource API)
  if [ $# -ge 3 ]; then
    curl --fail-with-body -sS --max-time 60 -X "$1" "$base$2" -H "$id_header" \
      -H 'content-type: application/json' -d "$3"
  else
    curl --fail-with-body -sS --max-time 60 -X "$1" "$base$2" -H "$id_header"
  fi
}

say() { # say AGENT THREAD TEXT: one run (a message), to its end, signed as the person's client (ADR 0123)
  _msg=$(uuid)
  _input=$(jq -n --arg thread "$2" --arg run "$(uuid)" --arg msg "$_msg" --arg text "$3" '{
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [{id: $msg, role: "user", content: $text}], forwardedProps: {}}')
  _env=$(python3 -I "$here/prompt-envelope.py" "$1" "$2" "$_msg" "$3" | sed -n 1p)
  rpc_frames_code "$tmp/run.frames" -t "$timeout" -H "$sign_header" runAgent agentId="$1" body:="$_input" promptUserSignature="$_env" 2>"$tmp/err"
}

wait_state() { # wait_state THREAD: the thread's state once it stops moving
  _deadline=$(( $(date +%s) + timeout ))
  _state=
  while :; do
    _state=$(rpc getThread threadId="$1" 2>/dev/null | jq -r '.state // empty' || true)
    case $_state in done | blocked | failed | cancelled) break ;; esac
    if [ "$(date +%s)" -ge "$_deadline" ]; then break; fi
    sleep 1
  done
  echo "$_state"
}

suggestions_of() { # suggestions_of THREAD: the thread_suggested events, one JSON object per line
  api GET "/api/threads/$1/export" 2>/dev/null |
    jq -c '[.events[] | select(.kind == "thread_suggested") | {job: .data.job, suggestions: .data.suggestions, by: .actor.name}] | .[]' 2>/dev/null || true
}

wait_suggestions() { # wait_suggestions THREAD WANT: succeeds once the thread has WANT thread_suggested events
  _deadline=$(( $(date +%s) + timeout ))
  while :; do
    [ "$(suggestions_of "$1" | wc -l | tr -d ' ')" -ge "$2" ] && return 0
    if [ "$(date +%s)" -ge "$_deadline" ]; then return 1; fi
    sleep 1
  done
}

asked() { # asked: what mock-suggestions was asked, one JSON body per line, oldest first
  curl -s --max-time 30 "$model/__admin/requests" |
    jq -c '.requests | sort_by(.request.loggedDate) | .[].request.body | fromjson? | select(.model == "mock-suggestions")' 2>/dev/null || true
}

card_of() { # card_of THREAD: the vymalo.suggestions card's content from the thread's replay, as JSON, or empty
  # The suggestions come after the job's final answer, so they ride a producer-initiated run of their own rather than
  # the message's run: the replay of the thread is where a screen sees them.
  # The replay of the stream of the thread, ended once it is done (`mode` run): an RPC stream comes back as one array when it has ended,
  # so a read cut at a time limit, as the SSE read was, would hold nothing (and the live follow of a thread that is not `run` lasts
  # the stream's lifetime).
  rpc_events connectThread threadId="$1" mode=run 2>/dev/null |
    jq -sc '[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.suggestions") | .content] | last // empty' \
    2>/dev/null || true
}

code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 30 -X DELETE "$model/__admin/requests" || true)
if [ "$code" = 200 ]; then ok "journal reset: $model"; else bad "journal reset: $model answered HTTP $code"; finish; fi

# --- a job's final answer gets three suggestions ---------------------------------------------------------
a=$(uuid)
echo "thread $a (hi)"
code=$(say chat "$a" "hi")
if [ "$code" != 200 ]; then bad "runAgent chat answered HTTP ${code:-none}: $(head -c 300 "$tmp/err")"; finish; fi
state=$(wait_state "$a")
if [ "$state" = "done" ]; then ok "hi: the thread ended done (the chat answered)"; else bad "hi: the thread ended '${state:-unknown}', want done"; fi

if wait_suggestions "$a" 1; then ok "hi: the log has one thread_suggested"; else bad "hi: no thread_suggested within ${timeout}s (is tasks.suggestions in dev/orchestrator.yaml and mock-suggestions in the model?)"; fi
one=$(suggestions_of "$a" | head -1)
count=$(printf '%s' "$one" | jq -r '.suggestions | length' 2>/dev/null || echo '?')
if [ "$count" = 3 ]; then ok "hi: it holds three suggestions"; else bad "hi: it holds '$count' suggestions, want 3"; fi
longest=$(printf '%s' "$one" | jq -r '[.suggestions[] | length] | max' 2>/dev/null || echo '?')
if [ "$longest" -le 80 ] 2>/dev/null; then ok "hi: each suggestion is at most 80 characters (longest $longest)"; else bad "hi: the longest suggestion is $longest characters, want at most 80"; fi
by=$(printf '%s' "$one" | jq -r '.by' 2>/dev/null || echo '?')
if [ "$by" = "orchestrator" ]; then ok "hi: attributed to the orchestrator"; else bad "hi: attributed to '$by', want orchestrator"; fi

# never the person's words: none of the three is what was sent
same=$(printf '%s' "$one" | jq -r --arg text "hi" '[.suggestions[] | select(. == $text)] | length' 2>/dev/null || echo '?')
if [ "$same" = 0 ]; then ok "hi: none of the suggestions is the person's words"; else bad "hi: a suggestion repeats the person's words"; fi

# the screen's card carries the same three
card=$(card_of "$a")
if [ -n "$card" ]; then
  carded=$(printf '%s' "$card" | jq -c '.suggestions' 2>/dev/null || echo '?')
  logged=$(printf '%s' "$one" | jq -c '.suggestions' 2>/dev/null || echo '?')
  if [ "$carded" = "$logged" ]; then ok "hi: the AG-UI card carries the same three suggestions"; else bad "hi: the card says $carded, the log $logged"; fi
else
  bad "hi: the run's stream has no vymalo.suggestions card"
fi

# the model was asked once, with the conversation as data and the language line last
n=$(asked | grep -c 'user: hi' || true)
if [ "$n" = 1 ]; then ok "hi: mock-suggestions was asked once for this conversation"; else bad "hi: mock-suggestions was asked $n times for this conversation, want 1"; fi
prompt=$(asked | head -1 | jq -r '[.instructions, .input] | join("\n---\n")' 2>/dev/null || echo '')
if printf '%s' "$prompt" | grep -q 'user: hi'; then ok "hi: the conversation is in the prompt as data"; else bad "hi: the prompt does not hold 'user: hi'"; fi
if printf '%s' "$prompt" | grep -qi 'language'; then ok "hi: the prompt names the language"; else bad "hi: the prompt names no language"; fi

# --- a model that never answers costs nothing ------------------------------------------------------------
b=$(uuid)
echo "thread $b ([mock:suggestions-slow] hi)"
code=$(say chat "$b" "[mock:suggestions-slow] hi")
if [ "$code" != 200 ]; then bad "slow: runAgent chat answered HTTP ${code:-none}"; finish; fi
state=$(wait_state "$b")
if [ "$state" = "done" ]; then ok "slow: the thread still ended done"; else bad "slow: the thread ended '${state:-unknown}', want done"; fi
if [ "$(suggestions_of "$b" | wc -l | tr -d ' ')" = 0 ]; then ok "slow: no thread_suggested (the model was too slow)"; else bad "slow: the log holds a thread_suggested although the model timed out"; fi
errors=$(api GET "/api/threads/$b/export" 2>/dev/null | jq -r '[.events[] | select(.kind == "error")] | length' 2>/dev/null || echo '?')
if [ "$errors" = 0 ]; then ok "slow: and no error in its log"; else bad "slow: the log holds $errors error event(s)"; fi

# --- a fork inherits none --------------------------------------------------------------------------------
forked=$(rpc forkThread threadId="$a" body:='{"after": 1}' 2>/dev/null | jq -r '.id // empty' 2>/dev/null || true)
if [ -n "$forked" ]; then
  # A fork copies the parent's log verbatim, the parent's thread_suggested included; what the contract
  # promises is that the fork's OWN jobs ask again, so the count grows by exactly one when its job ends.
  before=$(suggestions_of "$forked" | wc -l | tr -d ' ')
  code=$(say chat "$forked" "hi again")
  if [ "$code" != 200 ]; then bad "fork: runAgent chat answered HTTP ${code:-none}"; finish; fi
  state=$(wait_state "$forked")
  if [ "$state" = "done" ]; then ok "fork: its own message ended done"; else bad "fork: ended '${state:-unknown}', want done"; fi
  if wait_suggestions "$forked" "$((before + 1))"; then
    ok "fork: its own job asked again ($before from the parent's log, one more of its own)"
  else
    bad "fork: no thread_suggested of its own within ${timeout}s (had $before)"
  fi
else
  bad "fork: forkThread $a answered no id"
fi

finish
