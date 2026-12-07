#!/usr/bin/env sh
# System-level test of the coder asking with a question set (`questions/v1`, ADR 0129, docs/api/questions-v1.md): the
# coder asks three questions at once with its `questions` tool, the orchestrator reads the set and ends the run with an
# interrupt that carries it (`metadata["vymalo.questions"]`) and a response schema generated from it, an answer that breaks
# a rule is refused with 422 and its code (nothing is written, the set stays open), and a good answer reaches the coder as
# data, so that it goes on with what was chosen.
#
#   dev/questions-e2e.sh
#
# Start the `app` profile first (the coder image is about 3 GB, linux/amd64 only):
#
#   docker compose --profile app up -d --build --wait
#
# The script speaks AG-UI, as the web does (docs/api/agui.md). The coder's model is `mock-coder`: a task that carries
# `[mock:choices]` makes it call `questions` with three single-choice questions (database, login, where it runs), and it answers
# the person's choices with "Going with Postgres, Keycloak and Compose." (dev/coder/wiremock/mock-openai/mappings/coder-choices.json,
# vendored from adam-rs). No repository, GitHub or OpenCode is involved.
#
# It prints one ok or FAIL line per check and exits 1 if any failed:
#   * the coder's card lists questions/v1;
#   * RUN 1, "[mock:choices] set up the project": the run ends RUN_FINISHED (interrupt) and the thread `blocked`; the interrupt
#     carries one set of three questions (db, auth, deploy) and a response schema;
#   * RUN 2, an answer with one question missing: the run is refused, 422 `missing_required`, and the thread still waits;
#   * RUN 3, the answers (db=pg, auth=keycloak, deploy=compose): the thread's log holds `questions_asked` and
#     `questions_answered` (outcome answered), and the coder's next words quote "Postgres", "Keycloak" and "Compose" (the
#     mock says that only when the model was given the answer as `chose pg`).
# Exit status 0 when every check passed.
#
# Environment (defaults match compose.yaml on one machine):
#   BASE_URL         http://127.0.0.1:${EDGE_PORT:-8080}, the compose `edge`: oauth2-proxy in front of the API (ADR 0033)
#   AUTH_EMAIL       dev@example.com, the user: a token of the mock issuer (dev/auth-header.sh)
#   MOCK_OPENAI_URL  http://127.0.0.1:${MOCK_OPENAI_PORT:-8091}, the coder's model
#   CODER_URL        http://127.0.0.1:${CODER_PORT:-8090}, the coder itself, only to read its card
#   TIMEOUT          120    seconds to wait for a run to end
#
# It EMPTIES the request journal of `mock-openai` first, so run it on a stack you are not in the middle of another
# scenario on. Needs curl, jq and python3 for a v7 UUID. Verified by CI only, in .github/workflows/coder-e2e.yml.
set -eu

base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
email=${AUTH_EMAIL:-dev@example.com}
id_header=$(sh "$(dirname "$0")/auth-header.sh" "$email")
openai=${MOCK_OPENAI_URL:-http://127.0.0.1:${MOCK_OPENAI_PORT:-8091}}
openai=${openai%/}
coder=${CODER_URL:-http://127.0.0.1:${CODER_PORT:-8090}}
coder=${coder%/}
timeout=${TIMEOUT:-120}

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
finish() {
  if [ "$fail" -eq 0 ]; then echo "questions e2e passed"; else echo "questions e2e FAILED"; exit 1; fi
}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

api() { # api METHOD PATH: the body on stdout, non-zero when the status is not 2xx (the resource API)
  curl --fail-with-body -sS --max-time 60 -X "$1" "$base$2" -H "$id_header"
}

uuid() { python3 -c 'import os,time;m=time.time_ns()//1000000;print("%08x-%04x-7%03x-%04x-%012x"%(m>>16,m&65535,int.from_bytes(os.urandom(2),"big")&4095,32768|int.from_bytes(os.urandom(2),"big")&16383,int.from_bytes(os.urandom(6),"big")))' 2>/dev/null || { cat /proc/sys/kernel/random/uuid 2>/dev/null || uuidgen | tr 'A-F' 'a-f'; }; }

# A stream that ends is not a run that ended: the orchestrator ends every SSE stream after a minute (ADR 0082), and the
# coder's run is not the mock's, so the client reopens the run from the last `id:` it saw and sees each later event once
# (dev/lib/rpc.sh).
# shellcheck disable=SC1091
. "$(dirname "$0")/lib/rpc.sh"

sha256_hex() { # the SHA-256 of stdin, as 64 lower-case hex digits
  if command -v sha256sum >/dev/null 2>&1; then sha256sum | cut -d ' ' -f 1; else shasum -a 256 | cut -d ' ' -f 1; fi
}

# canonical_digest FILE: "sha256:" and the hash of the canonical JSON of FILE: keys sorted, no whitespace, no trailing
# newline. For a catalog (ASCII keys, integers) this is what the web computes (docs/api/ui-catalog-v2.md, "Digest").
canonical_digest() {
  printf 'sha256:%s' "$(printf '%s' "$(jq -cS . "$1")" | sha256_hex)"
}

# --- one thread ---------------------------------------------------------------------------------------------
thread=$(uuid)
echo "thread $thread"

# stream INPUT_FILE LABEL: POST the RunAgentInput to the coder and wait for the run to end. Sets
#   outcome   how the run stream ended (success, interrupt, error: <code>, or empty)
#   state     the state the thread ended in
#   said      the words the coder spoke in this run (the assistant messages of its stream), joined
#   events    the file holding every frame of the thread so far (a JSON array)
stream() {
  _deadline=$(( $(date +%s) + timeout ))
  _code=$(rpc_frames_code "$tmp/run.frames" -t "$timeout" runAgent agentId=adam body:=@"$1" 2>"$tmp/err")
  if [ "$_code" != 200 ]; then
    bad "$2: runAgent adam answered HTTP ${_code:-none}: $(head -c 300 "$tmp/err") $(head -c 400 "$tmp/run.frames" 2>/dev/null)"
    finish
  fi
  rpc_run_to_end "$thread" "$tmp/run.frames" "$timeout"
  outcome=$(rpc_events_of "$tmp/run.frames" | jq -rs '[.[] | select(.type == "RUN_FINISHED" or .type == "RUN_ERROR")] | last
    | if . == null then "" elif .type == "RUN_ERROR" then "error: \(.code // "")" else (.outcome.type // "success") end' 2>/dev/null || true)
  # The words of each assistant message as a client keeps them, the messages joined with a space. Since adam-rs cf6ddbb the
  # answer is shown while it is written (text-stream/v1, docs/api/agui.md, "Live text"): the run stream holds it as several
  # deltas, a live one continuing from its `metadata["vymalo.live"].offset` (UTF-16 code units; the mock's words are ASCII, so
  # they are jq's string positions) and the log's final one completing the same message, so deltas are not joined by a space.
  said=$(rpc_events_of "$tmp/run.frames" | jq -rs 'reduce .[] as $f ({order: [], text: {}};
      if $f.type == "TEXT_MESSAGE_START" and $f.role == "assistant" then
        (if (.text | has($f.messageId)) then . else (.order += [$f.messageId] | .text[$f.messageId] = "") end)
      elif $f.type == "TEXT_MESSAGE_CONTENT" and (.text | has($f.messageId)) then
        .text[$f.messageId] |= ((if $f.metadata["vymalo.live"].offset != null then .[0:$f.metadata["vymalo.live"].offset] else . end) + $f.delta)
      else . end)
    | [.order[] as $id | .text[$id]] | join(" ")' 2>/dev/null || true)
  state=
  while :; do
    state=$(rpc getThread threadId="$thread" 2>/dev/null | jq -r '.state // empty' || true)
    case $state in done | blocked | failed | cancelled) break ;; esac
    if [ "$(date +%s)" -ge "$_deadline" ]; then break; fi
    sleep 2
  done
  events=$tmp/events.json
  rpc_events connectThread threadId="$thread" mode=run 2>/dev/null | jq -s '.' > "$events" 2>/dev/null ||
    echo '[]' > "$events"
  echo "$2: the coder said: ${said:-<nothing>}"
}

# why EVENTS: what the thread said about a failure, to help whoever reads the log.
why() {
  jq -r '.[] | select(.type == "RUN_ERROR" or (.type == "ACTIVITY_SNAPSHOT" and (.activityType == "vymalo.status" or .activityType == "vymalo.error")))
         | "     \(.type) \(.activityType // "") \(.content.status // "") \(.content.message // .content.detail // .message // "")"' "$1" | head -n 20
}

# requests: the bodies and statuses of the requests the coder's model mock got for mock-coder, oldest first
# (WireMock's journal lists the newest first), as a JSON array of {status, body}.
requests() {
  curl -s --max-time 30 "$openai/__admin/requests" |
    jq -c '[.requests | reverse | .[] | {status: .response.status, body: (.request.body | fromjson? // {})} | select(.body.model == "mock-coder")]' 2>/dev/null || echo '[]'
}
# --- the coder and its card --------------------------------------------------------------------------------
questions_uri=https://agents.vymalo.com/a2a/extensions/questions/v1
code=$(curl -s -o "$tmp/card.json" -w '%{http_code}' --max-time 30 "$coder/.well-known/agent-card.json" || true)
if [ "$code" != 200 ]; then
  bad "the coder's card: GET $coder/.well-known/agent-card.json answered HTTP ${code:-none} (is the coder's port published? CODER_URL names it)"
elif jq -e --arg u "$questions_uri" '.capabilities.extensions[]? | select(.uri == $u)' "$tmp/card.json" >/dev/null 2>&1; then
  ok "the coder's card lists $questions_uri"
else
  bad "the coder's card does not list $questions_uri (is the image pinned in compose.yaml adam-rs v0.24.0 or later?)"
fi

code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 30 -X DELETE "$openai/__admin/requests" || true)
if [ "$code" = 200 ]; then ok "journal reset: $openai"; else bad "journal reset: $openai answered HTTP $code"; fi


# input_message TEXT: the RunAgentInput of a run with one new user message.
input_message() {
  jq -nc --arg thread "$thread" --arg run "$(uuid)" --arg msg "$(uuid)" --arg text "$1" '{
      threadId: $thread, runId: $run, state: {}, tools: [], context: [],
      messages: [{id: $msg, role: "user", content: $text}]}'
}

# resume_input INTERRUPT ANSWER: the RunAgentInput of a run that answers an interrupt with the answer (a JSON object).
resume_input() {
  jq -nc --arg thread "$thread" --arg run "$(uuid)" --arg int "$1" --argjson answer "$2" '{
      threadId: $thread, runId: $run, state: {}, tools: [], context: [], messages: [],
      resume: [{interruptId: $int, status: "resolved", payload: $answer}]}'
}

# --- RUN 1: three questions at once, as one set ------------------------------------------------------------------
echo
echo "run 1: [mock:choices]"
input_message '[mock:choices] set up the project' > "$tmp/run1.json"
stream "$tmp/run1.json" "run 1"
if [ "$outcome" = interrupt ]; then
  ok "run 1: the run stream ended with RUN_FINISHED (interrupt): the coder waits for the person"
else
  bad "run 1: the run stream ended with '${outcome:-no terminal event}', want RUN_FINISHED (interrupt)"
fi
if [ "$state" = blocked ]; then
  ok "run 1: the thread ended blocked (the coder asked)"
else
  bad "run 1: the thread ended '${state:-unknown}' (after at most ${timeout}s), want blocked"
  why "$events"
fi
interrupt=$(rpc_events_of "$tmp/run.frames" | jq -sc '[.[] | select(.type == "RUN_FINISHED")] | last | .outcome.interrupts[0] // {}' 2>/dev/null || echo '{}')
int_id=$(printf '%s' "$interrupt" | jq -r '.id // empty')
ask_id=$(printf '%s' "$interrupt" | jq -r '.metadata["vymalo.questions"].askId // empty')
if printf '%s' "$interrupt" | jq -e '.metadata["vymalo.questions"] | (.questions | map(.id)) == ["db", "auth", "deploy"] and (.questions | all(.kind == "single"))' >/dev/null 2>&1; then
  ok "run 1: the interrupt carries one set of three single-choice questions: db, auth, deploy"
else
  bad "run 1: the interrupt does not carry the set: $(printf '%s' "$interrupt" | head -c 500)"
fi
if printf '%s' "$interrupt" | jq -e '.responseSchema | type == "object" and (.required != ["text"])' >/dev/null 2>&1; then
  ok "run 1: the interrupt has a response schema generated from the set"
else
  bad "run 1: the interrupt's responseSchema is missing or the old {text} one: $(printf '%s' "$interrupt" | head -c 500)"
fi
if [ -z "$int_id" ] || [ -z "$ask_id" ]; then
  bad "run 1: no interrupt id or askId to answer"
  finish
fi

# --- RUN 2: an answer that breaks a rule ---------------------------------------------------------------------------
echo
echo "run 2: an answer with a question missing"
resume_input "$int_id" "$(jq -nc --arg a "$ask_id" '{askId: $a, answers: [{id: "db", choices: ["pg"]}]}')" > "$tmp/run2.json"
_code=$(rpc_frames_code "$tmp/run2.frames" -t "$timeout" runAgent agentId=adam body:=@"$tmp/run2.json" 2>"$tmp/err" || true)
# A run refused before its stream opens prints `refused` (dev/lib/rpc.sh); the status is in the error it wrote, and the contract's code
# leads the message of the /rpc error body (`<code>: <detail>`), which rpc_error_code reads.
if [ "$_code" = refused ] && grep -q 'HTTP 422' "$tmp/err"; then
  ok "run 2: the answer is refused with 422"
else
  bad "run 2: the answer was answered '${_code:-none}', want refused with HTTP 422: $(head -c 300 "$tmp/err") $(head -c 300 "$tmp/run2.frames" 2>/dev/null)"
fi
refusal=$(rpc_error_code "$tmp/run2.frames")
if [ "$refusal" = missing_required ]; then
  ok "run 2: the code is missing_required"
else
  bad "run 2: the code is '${refusal:-none}', want missing_required: $(head -c 300 "$tmp/run2.frames" 2>/dev/null)"
fi
now=$(rpc getThread threadId="$thread" 2>/dev/null | jq -r '.state // empty' || true)
if [ "$now" = blocked ]; then ok "run 2: nothing was written, the thread still waits"; else bad "run 2: the thread is '${now:-unknown}', want blocked"; fi

# --- RUN 3: the answers ---------------------------------------------------------------------------------------------
echo
echo "run 3: the answers db=pg, auth=keycloak, deploy=compose"
resume_input "$int_id" "$(jq -nc --arg a "$ask_id" '{askId: $a, answers: [
  {id: "db", choices: ["pg"]}, {id: "auth", choices: ["keycloak"]}, {id: "deploy", choices: ["compose"]}]}')" > "$tmp/run3.json"
stream "$tmp/run3.json" "run 3"
case $outcome in
  interrupt | success) ok "run 3: the run stream ended with RUN_FINISHED ($outcome)" ;;
  *) bad "run 3: the run stream ended with '${outcome:-no terminal event}', want RUN_FINISHED" ;;
esac
case $state in
  blocked | done) ok "run 3: the thread ended $state, not failed" ;;
  *) bad "run 3: the thread ended '${state:-unknown}' (after at most ${timeout}s), want blocked or done"; why "$events" ;;
esac
for word in Postgres Keycloak Compose; do
  case $said in
    *"$word"*) ok "run 3: the coder's next words quote $word" ;;
    *) bad "run 3: the coder's next words do not quote $word" ;;
  esac
done
if api GET "/api/threads/$thread/export" > "$tmp/export.json" 2>"$tmp/err"; then
  asked=$(jq -r '[.events[] | select(.kind == "questions_asked")] | length' "$tmp/export.json")
  answered=$(jq -c '[.events[] | select(.kind == "questions_answered") | .data] | first // {}' "$tmp/export.json")
  if [ "$asked" = 1 ]; then ok "run 3: the log holds one questions_asked"; else bad "run 3: the log holds $asked questions_asked, want one"; fi
  if printf '%s' "$answered" | jq -e --arg a "$ask_id" '.askId == $a and .outcome == "answered" and (.answers.answers | length) == 3' >/dev/null 2>&1; then
    ok "run 3: the log holds questions_answered (outcome answered, three entries)"
  else
    bad "run 3: questions_answered is $answered"
  fi
else
  bad "run 3: GET /api/threads/$thread/export: $(head -c 300 "$tmp/err") $(head -c 300 "$tmp/export.json")"
fi
reqs=$(requests)
errors=$(printf '%s' "$reqs" | jq -r '[.[] | select(.status != 200)] | length')
if [ "$errors" = 0 ]; then ok "the coder's model answered every request without an error"; else bad "the coder's model answered $errors requests with an error"; fi

echo
finish
