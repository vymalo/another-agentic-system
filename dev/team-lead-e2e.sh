#!/usr/bin/env sh
# System-level example of a team lead that reads its thread (ADR 0074, docs/api/team-reading-v1.md; how-to:
# docs/guides/run-a-team-chat-locally.md, "Read the thread as the lead"): the lead of a saved team is `team-lead`, a folder agent on a scripted model
# (dev/agents/team-lead/agent, dev/wiremock/model/mappings/team-lead.json). It calls the thread's own `read_thread` tool, which a WireMock agent
# cannot (dev/team-e2e.sh).
#
#   dev/team-lead-e2e.sh
#
# Start the `app` profile first (the mock issuer is built with the user below, so build it):
#
#   docker compose --profile app up -d --build --wait
#
# The preset `lead-reads` has two members: `lead` (agent `team-lead`) and `helper` (agent `mock-team-writer`, which never gets a turn). The script
# runs as `team@example.com` (dev/mock-oidc/users.json), as dev/team-e2e.sh does, and prints one ok or FAIL line per check; it exits 1 if any failed:
#   * the preset is saved, and a chat started with it (`forwardedProps["vymalo.team"]`) is the lead's;
#   * the message `[mock:team-read]` makes the lead read the thread's steps 30 times (`read_thread`, `include: "steps"`), one call a turn. Every second call
#     also passes `cursor: "0.0"`, the first page again: the agent refuses a third call in a row with the same arguments and result, and a read may
#     not see the step of the call before it yet. Each call is a
#     tool step, so the log holds 60 `agent_step` events or more, and the thread ends `done` with the lead's words. The model's journal says that the
#     tool was offered to the model, and that the last result is a page of entries (`pieces`), not a refusal;
#   * a second message `[mock:team-summary]` makes the lead ask for the summary (`include: "summary"`). The log now holds more than 50 events, so the
#     orchestrator asks its `description` model (`mock-description`, "Mock thread description.") and writes a `team_summary` event for a range
#     from event 1 to a multiple of 50; the tool's result and the lead's words say the same text.
# Not here: the members' own tokens (only the lead's agent may call the team tools today).
#
# Environment (defaults match compose.yaml on one machine):
#   BASE_URL        http://127.0.0.1:${EDGE_PORT:-8080}, the compose `edge`
#   AUTH_EMAIL      team@example.com
#   MOCK_MODEL_URL  http://127.0.0.1:${MOCK_MODEL_PORT:-8094}   the scripted models (WireMock admin API)
#   TIMEOUT         180    seconds to wait for each step
#
# It EMPTIES the request journal of `mock-model` first. Needs curl and jq (and python3 for a v7 UUID; /proc or uuidgen are the fallback).
# Verified by CI only, in .github/workflows/coder-e2e.yml (dev/e2e-all.sh, scenario `team-lead`).
set -eu

base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
email=${AUTH_EMAIL:-team@example.com}
# The API wants a bearer token of the mock issuer (ADR 0033): dev/auth-header.sh prints the header line.
# id_header is read by dev/lib/rpc.sh, which shellcheck does not follow
# shellcheck disable=SC2034
id_header=$(sh "$(dirname "$0")/auth-header.sh" "$email")
# The same person as the signing client (`auth.signingClients`), for the run whose answer needs the orchestrator's own model call (see `send`).
sign_header=$(OIDC_AZP=dev-signing sh "$(dirname "$0")/auth-header.sh" "$email")
# shellcheck disable=SC1091
. "$(dirname "$0")/lib/rpc.sh"
model=${MOCK_MODEL_URL:-http://127.0.0.1:${MOCK_MODEL_PORT:-8094}}
model=${model%/}
timeout=${TIMEOUT:-180}
reads=30

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
finish() {
  if [ "$fail" -eq 0 ]; then echo "team lead e2e passed"; else echo "team lead e2e FAILED"; exit 1; fi
}
expect() { # expect DESCRIPTION ACTUAL EXPECTED
  if [ "$2" = "$3" ]; then ok "$1"; else bad "$1: expected '$3', got '$2'"; fi
}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

for tool in curl jq; do
  command -v "$tool" >/dev/null 2>&1 || { echo "$tool is required and was not found" >&2; exit 2; }
done

uuid() { python3 -c 'import os,time;m=time.time_ns()//1000000;print("%08x-%04x-7%03x-%04x-%012x"%(m>>16,m&65535,int.from_bytes(os.urandom(2),"big")&4095,32768|int.from_bytes(os.urandom(2),"big")&16383,int.from_bytes(os.urandom(6),"big")))' 2>/dev/null || cat /proc/sys/kernel/random/uuid 2>/dev/null || uuidgen | tr '[:upper:]' '[:lower:]'; }

# log THREAD: the thread's log (the export) in $tmp/log.json; an empty one when it cannot be read.
log() {
  export_json "$1" >"$tmp/log.json" 2>/dev/null || echo '{"events":[]}' >"$tmp/log.json"
}

# wait_log THREAD JQ N DESCRIPTION: waits (up to TIMEOUT seconds) until the log holds at least N events for which the jq filter JQ is true.
wait_log() {
  _deadline=$(( $(date +%s) + timeout ))
  while :; do
    log "$1"
    _n=$(jq -r "[.events[] | select($2)] | length" "$tmp/log.json" 2>/dev/null || echo 0)
    if [ "$_n" -ge "$3" ]; then ok "the log has $4"; return 0; fi
    if [ "$(date +%s)" -ge "$_deadline" ]; then bad "the log has no $4 after ${timeout}s (it has $(jq -r '.events | length' "$tmp/log.json" 2>/dev/null || echo 0) events)"; return 1; fi
    sleep 2
  done
}

# wait_state THREAD WANT: waits until the thread is in the state WANT; prints the state it ended in.
wait_state() {
  _deadline=$(( $(date +%s) + timeout ))
  while :; do
    _state=$(rpc getThread threadId="$1" 2>/dev/null | jq -r '.state // empty' || true)
    if [ "$_state" = "$2" ] || [ "$(date +%s)" -ge "$_deadline" ]; then echo "${_state:-unknown}"; return 0; fi
    sleep 2
  done
}

# why_not_done THREAD STATE: unless STATE is `done`, prints what the log says about the end of the turn: the data of its `turn_finished`,
# `agent_status` and `error` events, one a line, cut short, with anything that reads as a credential masked.
why_not_done() {
  [ "$2" != "done" ] || return 0
  log "$1"
  jq -r '.events[] | select(.kind == "turn_finished" or .kind == "agent_status" or .kind == "error")
    | "     \(.kind): \(.data | tojson
        | gsub("(?i)(?<k>bearer|basic|token|secret|password|key)(?<s>[\"\\\\:= ]+)[^\"\\\\ ,}]{8,}"; "\(.k)\(.s)***")
        | gsub("eyJ[A-Za-z0-9_.-]{10,}"; "***") | .[0:600])"' "$tmp/log.json" || true
}

# send THREAD TEXT FILE [PROPS] [SIGN]: runs one message of the person in THREAD (a new thread when it is new) and reads the run to its end.
# With SIGN set to `sign` the run is sent as the signing client with the person's prompt envelope (ADR 0123), which is what the orchestrator's own
# model calls need: the summary of `read_thread` is written by the utility model and makes no call for a thread whose latest message has none.
# The envelope binds `forwardedProps` as `{}` (dev/prompt-envelope.py), so only a run with no props can be signed.
send() {
  _props=${4:-}
  [ -n "$_props" ] || _props='{}'
  jq -n --arg thread "$1" --arg run "$(uuid)" --arg msg "$(uuid)" --arg text "$2" --argjson props "$_props" '{
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [{id: $msg, role: "user", content: $text}], forwardedProps: $props}' >"$tmp/run.json"
  if [ "${5:-}" = sign ]; then
    _env=$(python3 -I "$(dirname "$0")/prompt-envelope.py" team-lead "$1" "$(jq -r '.messages[0].id' "$tmp/run.json")" "$2" | sed -n 1p)
    _code=$(rpc_frames_code "$3" -t "$timeout" -H "$sign_header" runAgent agentId=team-lead body:=@"$tmp/run.json" promptUserSignature="$_env" 2>"$tmp/err")
  else
    _code=$(rpc_frames_code "$3" -t "$timeout" runAgent agentId=team-lead body:=@"$tmp/run.json" 2>"$tmp/err")
  fi
  rpc_run_to_end "$1" "$3" "$timeout" || true
  echo "$_code"
}

# tool_results MARKER CALL_ID: what the last request of the lead's model whose body holds MARKER got back for the tool call CALL_ID, one JSON string per
# line (the model's journal lists the newest first, and an agent streams its calls: the body is the request as sent).
tool_results() {
  curl -s --max-time 30 "$model/__admin/requests" |
    jq -r --arg m "$1" --arg id "$2" '[.requests | reverse | .[] | (.request.body | fromjson? // {})
      | select(.model == "mock-team-lead" and ((.messages // []) | length) > 0 and ((.messages | tostring) | contains($m)))
      | (.messages[] | select(.role == "tool" and .tool_call_id == $id) | .content)] | last // empty' 2>/dev/null || true
}

# --- the stack ---------------------------------------------------------------------------------------------------------
agents=$(rpc listAgents 2>"$tmp/err" | jq -r '[.[].id] | join(" ")' 2>/dev/null || true)
for a in team-lead mock-team-writer; do
  case " $agents " in
    *" $a "*) ;;
    *) echo "the agent '$a' is not listed by listAgents (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
  esac
done
ok "listAgents lists the lead's agent and the helper's"
cfg=$(rpc getConfig 2>/dev/null || echo '{}')
if [ "$(printf '%s' "$cfg" | jq -r '.teams.limit // empty')" = "" ]; then
  echo "getConfig says no \`teams\` for $email: is the orchestrator a build with team presets (docs/api/teams-v1.md), and $email a user of dev/mock-oidc/users.json (rebuild mock-oidc)?" >&2
  exit 2
fi
ok "getConfig says teams"
max_handoffs=$(printf '%s' "$cfg" | jq -r '.teams.defaultMaxHandoffs')
push_tokens=$(printf '%s' "$cfg" | jq -r '.teams.defaultPushTokens')
_code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 30 -X DELETE "$model/__admin/requests" || true)
if [ "$_code" = 200 ]; then ok "journal reset: $model"; else bad "journal reset: $model answered HTTP $_code"; fi

# --- the preset --------------------------------------------------------------------------------------------------------
echo "== a preset whose lead is a folder agent"
for old in $(rpc listTeams 2>/dev/null | jq -r '.items[] | select(.name == "lead-reads") | "\(.id):\(.revision)"' 2>/dev/null || true); do
  rpc deleteTeam teamId="${old%%:*}" revision="${old#*:}" >/dev/null 2>&1 || true
done
jq -n --argjson h "$max_handoffs" --argjson p "$push_tokens" '{
  name: "lead-reads",
  title: "Lead reads",
  lead: "lead",
  members: [
    {name: "lead", target: {agentId: "team-lead"}, role: "Leads the team and reads what the thread has said."},
    {name: "helper", target: {agentId: "mock-team-writer"}, role: "Helps when the lead asks. It gets no turn in this example."}
  ],
  charter: "Read the thread when you are asked what the team has said.",
  maxHandoffs: $h,
  handoffApproval: "ask",
  pushTokens: $p
}' >"$tmp/preset.json"
if team=$(rpc createTeam body:=@"$tmp/preset.json" 2>"$tmp/err"); then
  team_id=$(printf '%s' "$team" | jq -r '.id // empty')
  ok "createTeam: $team_id at revision $(printf '%s' "$team" | jq -r '.revision')"
else
  bad "createTeam failed: $(head -c 300 "$tmp/err") $(printf '%s' "$team" | head -c 300)"
  finish
fi

# --- the lead reads the steps ------------------------------------------------------------------------------------------
echo "== the lead reads the steps of its thread, $reads times"
thread=$(uuid)
props=$(jq -nc --arg team "$team_id" '{"vymalo.team": $team}')
code=$(send "$thread" "Read the whole thread, a page at a time, and say how many times you read it. [mock:team-read]" "$tmp/run1.frames" "$props")
expect "runAgent with vymalo.team answers 200" "$code" "200"
state=$(wait_state "$thread" "done")
expect "the thread ends done: the lead answered and nothing waits" "$state" "done"
why_not_done "$thread" "$state"
# what the lead said and what its model was offered: the first thing to read when the steps do not come
log "$thread"
echo "     the lead said: $(jq -r '[.events[] | select(.kind == "agent_message") | .data.text] | last // "nothing" | .[0:200]' "$tmp/log.json")"
echo "     events: $(jq -r '[.events[].kind] | join(" ")' "$tmp/log.json")"
echo "     the model was offered: $(curl -s --max-time 30 "$model/__admin/requests" | jq -r '[.requests | reverse | .[] | (.request.body | fromjson? // {}) | select(.model == "mock-team-lead")] | first | [.tools[]?.function.name] | join(" ")' 2>/dev/null)"
wait_log "$thread" '.kind == "agent_step"' $(( reads * 2 )) "$(( reads * 2 )) step events or more: two for each of the $reads reads" || finish
log "$thread"
expect "team_formed holds the preset's lead and its members, in order" \
  "$(jq -r '[.events[] | select(.kind == "team_formed")] | first | "\(.data.lead) \([.data.members[].name] | join(","))"' "$tmp/log.json")" "lead lead,helper"
expect "the only turn is the lead's" "$(jq -r '[.events[] | select(.kind == "turn_started") | .data.member] | join(",")' "$tmp/log.json")" "lead"
expect "the lead's words say how many times it read" \
  "$(jq -r '[.events[] | select(.kind == "agent_message" and (.data.text // "" | contains("30 times")))] | length > 0' "$tmp/log.json")" "true"
expect "the model was offered read_thread, and the lead asked for the steps" \
  "$(tool_results '[mock:team-read]' tl-1 | jq -Rs 'length > 0')" "true"
last=$(tool_results '[mock:team-read]' "tl-$reads")
expect "the last result is a page of entries (pieces), not a refusal" \
  "$(printf '%s' "$last" | jq -Rs 'contains("pieces")')" "true"
expect "the page frames what it holds as data (a notice)" "$(printf '%s' "$last" | jq -Rs 'contains("notice")')" "true"
expect "the thread is the lead's: the page names the person's first message" \
  "$(printf '%s' "$last" | jq -Rs 'contains("Read the whole thread")')" "true"

# --- the lead reads the summary ----------------------------------------------------------------------------------------
echo "== the lead reads the summary"
events_now=$(jq -r '.events | length' "$tmp/log.json")
if [ "$events_now" -ge 50 ]; then ok "the log has $events_now events: a summary can be written for 1 to 50"; else bad "the log has only $events_now events, a summary needs 50"; fi
code=$(send "$thread" "Now read the summary of the thread and say what it holds. [mock:team-summary]" "$tmp/run2.frames" "{}" sign)
expect "the second message answers 200" "$code" "200"
wait_log "$thread" '.kind == "team_summary"' 1 "a team_summary event" || finish
state=$(wait_state "$thread" "done")
expect "the thread ends done again" "$state" "done"
why_not_done "$thread" "$state"
log "$thread"
expect "team_summary covers the thread from event 1 to a multiple of 50" \
  "$(jq -r '[.events[] | select(.kind == "team_summary")] | first | .data | "\(.from) \(.to % 50 == 0 and .to >= 50)"' "$tmp/log.json")" "1 true"
expect "the summary is the description model's text" \
  "$(jq -r '[.events[] | select(.kind == "team_summary")] | first | .data.text' "$tmp/log.json")" "Mock thread description."
expect "the summary was written once" "$(jq -r '[.events[] | select(.kind == "team_summary")] | length' "$tmp/log.json")" "1"
res=$(tool_results '[mock:team-summary]' tl-sum)
expect "the tool's result holds the summary" \
  "$(printf '%s' "$res" | jq -Rs 'contains("Mock thread description.")')" "true"
wait_log "$thread" '.kind == "agent_message" and ((.data.text // "") | contains("The summary says: Mock thread description."))' 1 "the lead's words with the summary" || true
expect "the turns are the lead's, two" "$(jq -r '[.events[] | select(.kind == "turn_started") | .data.member] | join(",")' "$tmp/log.json")" "lead,lead"

# --- clean up ----------------------------------------------------------------------------------------------------------
rev=$(rpc getTeam teamId="$team_id" 2>/dev/null | jq -r '.revision // empty')
if rpc deleteTeam teamId="$team_id" revision="$rev" >/dev/null 2>&1; then ok "deleteTeam removes the preset"; else bad "deleteTeam failed"; fi

finish
