#!/usr/bin/env sh
# System-level example of a team chat (ADR 0074, issue #377; docs/api/teams-v1.md and the pages it links; how-to:
# docs/guides/run-a-team-chat-locally.md): a person saves a team of three agents, starts a chat with it, answers a hand-off twice and a
# checkpoint once, and the log and the AG-UI stream say who spoke at each step.
#
#   dev/team-e2e.sh
#
# Start the `app` profile first (the mock issuer is built with the user below, so build it):
#
#   docker compose --profile app up -d --build --wait
#
# The three members are `mock-team-planner`, `mock-team-writer` and `mock-team-reviewer` (dev/agents.yaml): three names for one WireMock A2A
# agent, `mock-team` (dev/wiremock/team, ours). It answers as the member the orchestrator names in the message it sends ("You are @planner,"):
# the planner ends with the line `@writer ...`, the writer with `@reviewer ...` and the reviewer with `[checkpoint: ...]`. It is a test double:
# the orchestrator, not the mock, turns those last lines into a hand-off and a checkpoint (docs/api/team-handoffs-v1.md, team-checkpoints-v1.md).
#
# The script runs as `team@example.com` (dev/mock-oidc/users.json), which no other scenario uses. It prints one ok or FAIL line per check and
# exits 1 if any failed:
#   * the preset `release-notes` is saved (`createTeam`), listed and read back with its lead and its three members; getConfig says `teams`;
#   * a chat started with the preset (`forwardedProps["vymalo.team"]`) is the lead's: the run ends in an interrupt, the thread is `blocked`, the log
#     starts with `team_formed` (a copy of the preset) and the planner's turn, then `handoff_proposed` (proposal 1, planner to writer, the note), and
#     the mock got one message for the planner, told who the team is;
#   * `decideHandoff` (approve) writes `handoff_decided`, starts the writer, whose last line hands on to the reviewer (proposal 2); a second approve
#     starts the reviewer, whose `[checkpoint: ...]` line writes `team_checkpoint` (checkpoint 1, with its reason) and proposes no third hand-off;
#   * `decideCheckpoint` (continue) writes the person's answer, and the thread ends `done`;
#   * each member got exactly one message, and no member another's;
#   * the AG-UI stream holds the `vymalo.team` card (lead and members), the `vymalo.handoff` cards (the first ends `approved`), the
#     `vymalo.checkpoint` card (`continued`), and the lead's turn carries `metadata["vymalo.member"]`; the log holds each member's words.
#     The later members' frames are not in the stream replay, and the lead's words carry no label: an owner question, not asserted.
# Not here: `read_thread` and the team summary. The tool is called by a member's own agent over MCP, and a WireMock agent calls no tool
# (docs/guides/run-a-team-chat-locally.md, "What this example does not show").
#
# Environment (defaults match compose.yaml on one machine):
#   BASE_URL        http://127.0.0.1:${EDGE_PORT:-8080}, the compose `edge`
#   AUTH_EMAIL      team@example.com
#   MOCK_TEAM_URL   http://127.0.0.1:${MOCK_TEAM_PORT:-8105}   the agent (WireMock admin API)
#   TIMEOUT         120    seconds to wait for each step
#
# It EMPTIES the request journal of `mock-team` first. Needs curl and jq (and python3 for a v7 UUID; /proc or uuidgen are the fallback).
# Verified by CI only, in .github/workflows/coder-e2e.yml (dev/e2e-all.sh, scenario `team`).
set -eu

base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
email=${AUTH_EMAIL:-team@example.com}
# The API wants a bearer token of the mock issuer, not a header (ADR 0033): dev/auth-header.sh prints the header line.
# id_header is read by dev/lib/rpc.sh, which shellcheck does not follow
# shellcheck disable=SC2034
id_header=$(sh "$(dirname "$0")/auth-header.sh" "$email")
# shellcheck disable=SC1091
. "$(dirname "$0")/lib/rpc.sh"
mock=${MOCK_TEAM_URL:-http://127.0.0.1:${MOCK_TEAM_PORT:-8105}}
mock=${mock%/}
timeout=${TIMEOUT:-120}

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
finish() {
  if [ "$fail" -eq 0 ]; then echo "team e2e passed"; else echo "team e2e FAILED"; exit 1; fi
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
    if [ "$(date +%s)" -ge "$_deadline" ]; then bad "the log has no $4 after ${timeout}s"; return 1; fi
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

# kinds KIND: for each event of that kind in the log, the member it names (a hand-off: `from>to`), one per line.
members_of() {
  jq -r --arg k "$1" '.events[] | select(.kind == $k) | .data.member // empty' "$tmp/log.json"
}

# mock_texts: the text of each message the mock got, oldest first (WireMock's journal lists the newest first), one JSON string per line.
mock_texts() {
  curl -s --max-time 30 "$mock/__admin/requests" |
    jq -c '.requests | reverse | .[] | (.request.body | fromjson? // {}) | select(.method == "SendStreamingMessage") | .params.message.parts[0].text' 2>/dev/null || true
}

# --- the stack ---------------------------------------------------------------------------------------------------------
agents=$(rpc listAgents 2>"$tmp/err" | jq -r '[.[].id] | join(" ")' 2>/dev/null || true)
for a in mock-team-planner mock-team-writer mock-team-reviewer; do
  case " $agents " in
    *" $a "*) ;;
    *) echo "the agent '$a' is not listed by listAgents (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
  esac
done
ok "listAgents lists the three members' agents"
cfg=$(rpc getConfig 2>/dev/null || echo '{}')
if [ "$(printf '%s' "$cfg" | jq -r '.teams.limit // empty')" = "" ]; then
  echo "getConfig says no \`teams\` for $email: is the orchestrator a build with team presets (docs/api/teams-v1.md), and $email a user of dev/mock-oidc/users.json (rebuild mock-oidc)?" >&2
  exit 2
fi
ok "getConfig says teams"
max_handoffs=$(printf '%s' "$cfg" | jq -r '.teams.defaultMaxHandoffs')
push_tokens=$(printf '%s' "$cfg" | jq -r '.teams.defaultPushTokens')
_code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 30 -X DELETE "$mock/__admin/requests" || true)
if [ "$_code" = 200 ]; then ok "journal reset: $mock"; else bad "journal reset: $mock answered HTTP $_code"; fi

# --- the preset --------------------------------------------------------------------------------------------------------
echo "== a preset of three members"
# A name is unique for its owner: a preset an earlier run left is deleted first.
for old in $(rpc listTeams 2>/dev/null | jq -r '.items[] | select(.name == "release-notes") | "\(.id):\(.revision)"' 2>/dev/null || true); do
  rpc deleteTeam teamId="${old%%:*}" revision="${old#*:}" >/dev/null 2>&1 || true
done
jq -n --argjson h "$max_handoffs" --argjson p "$push_tokens" '{
  name: "release-notes",
  title: "Release notes",
  lead: "planner",
  members: [
    {name: "planner", target: {agentId: "mock-team-planner"}, role: "Plans the work and hands it to the writer."},
    {name: "writer", target: {agentId: "mock-team-writer"}, role: "Writes the draft and hands it to the reviewer."},
    {name: "reviewer", target: {agentId: "mock-team-reviewer"}, role: "Checks the draft and asks the person to confirm."}
  ],
  charter: "Write short release notes. Work in this order: the planner, the writer, the reviewer.",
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
expect "listTeams holds the preset with three members and the lead planner" \
  "$(rpc listTeams 2>/dev/null | jq -r --arg id "$team_id" '.items[] | select(.id == $id) | "\(.name) \(.lead) \(.memberCount)"')" "release-notes planner 3"
expect "getTeam reads the members back in order" \
  "$(rpc getTeam teamId="$team_id" 2>/dev/null | jq -r '[.members[].name] | join(",")')" "planner,writer,reviewer"

# --- the chat ----------------------------------------------------------------------------------------------------------
echo "== a chat with the team: the planner's turn and its hand-off"
thread=$(uuid)
jq -n --arg thread "$thread" --arg run "$(uuid)" --arg msg "$(uuid)" --arg team "$team_id" '{
  threadId: $thread, runId: $run, state: {}, tools: [], context: [],
  messages: [{id: $msg, role: "user", content: "Write the release notes for version 2."}],
  forwardedProps: {"vymalo.team": $team}}' >"$tmp/run.json"
# Any agent may be named: the thread is the lead's (docs/api/team-dispatch-v1.md, "Forming a team").
code=$(rpc_frames_code "$tmp/run.frames" -t "$timeout" runAgent agentId=mock-team-planner body:=@"$tmp/run.json" 2>"$tmp/err")
expect "runAgent with vymalo.team answers 200" "$code" "200"
rpc_run_to_end "$thread" "$tmp/run.frames" "$timeout" || true
expect "the run ends in an interrupt: the hand-off waits for the person" \
  "$(rpc_events_of "$tmp/run.frames" | jq -rs '[.[] | select(.type == "RUN_FINISHED")] | last | .outcome.type // ""' 2>/dev/null)" "interrupt"
expect "the interrupt's reason is handoff" \
  "$(rpc_events_of "$tmp/run.frames" | jq -rs '[.[] | select(.type == "RUN_FINISHED")] | last | .outcome.interrupts[0].reason // ""' 2>/dev/null)" "handoff"
expect "the thread is blocked on the person" "$(wait_state "$thread" blocked)" "blocked"
wait_log "$thread" '.kind == "handoff_proposed"' 1 "a hand-off proposal" || finish

expect "team_formed holds the preset's lead and its members, in order" \
  "$(jq -r '[.events[] | select(.kind == "team_formed")] | first | "\(.data.lead) \([.data.members[].name] | join(","))"' "$tmp/log.json")" \
  "planner planner,writer,reviewer"
expect "team_formed holds a copy of the preset's cap" \
  "$(jq -r '[.events[] | select(.kind == "team_formed")] | first | .data.maxHandoffs' "$tmp/log.json")" "$max_handoffs"
expect "the first turn is the lead's" "$(members_of turn_started | head -n 1)" "planner"
expect "handoff_proposed: proposal 1, from the planner to the writer, with the planner's note" \
  "$(jq -r '[.events[] | select(.kind == "handoff_proposed")] | first | .data | "\(.proposal) \(.from) \([.to] | flatten | join(",")) \(.note)"' "$tmp/log.json")" \
  "1 planner writer Write the release notes for version 2 from this plan."
expect "the thread has no second turn before the person answers" "$(members_of turn_started | tr '\n' ',')" "planner,"

texts=$(mock_texts)
expect "the mock got one message so far, for the planner" "$(printf '%s\n' "$texts" | grep -c 'You are @planner,')" "1"
if printf '%s\n' "$texts" | grep -q '@writer: Writes the draft' && printf '%s\n' "$texts" | grep -q '(lead)'; then
  ok "the planner was told who the team is, and who leads it"
else
  bad "the planner was not told the team: $(printf '%s' "$texts" | head -c 400)"
fi

echo "== the person approves hand-off 1: the writer's turn and its hand-off"
expect "decideHandoff approve answers with the member it goes to" \
  "$(rpc decideHandoff threadId="$thread" proposal:=1 body:='{"decision":"approve"}' 2>"$tmp/err" | jq -r '"\(.decision) \(.to | join(",")) \(.capped)"')" "approve writer false"
wait_log "$thread" '.kind == "handoff_proposed"' 2 "a second hand-off proposal" || finish
expect "handoff_decided by the person: approve" \
  "$(jq -r '[.events[] | select(.kind == "handoff_decided")] | first | .data.decision | if type == "object" then .kind else . end' "$tmp/log.json")" "approve"
expect "the writer's hand-off (proposal 2) goes to the reviewer" \
  "$(jq -r '[.events[] | select(.kind == "handoff_proposed")] | last | .data | "\(.proposal) \(.from) \([.to] | flatten | join(","))"' "$tmp/log.json")" "2 writer reviewer"
expect "a second approve of proposal 1 is stale (409)" \
  "$(rpc_http decideHandoff threadId="$thread" proposal:=1 body:='{"decision":"approve"}' 2>/dev/null || true)" "409"

echo "== the person approves hand-off 2: the reviewer's turn and its checkpoint"
expect "decideHandoff approve of proposal 2 goes to the reviewer" \
  "$(rpc decideHandoff threadId="$thread" proposal:=2 body:='{"decision":"approve"}' 2>"$tmp/err" | jq -r '"\(.decision) \(.to | join(","))"')" "approve reviewer"
wait_log "$thread" '.kind == "team_checkpoint" and .data.reason != null' 1 "a checkpoint" || finish
expect "the checkpoint is the reviewer's, number 1, with the reason it wrote" \
  "$(jq -r '[.events[] | select(.kind == "team_checkpoint" and .data.reason != null)] | first | .data | "\(.member) \(.checkpoint) \(.reason)"' "$tmp/log.json")" \
  "reviewer 1 The notes are ready to publish. Please confirm."
expect "the checkpoint wins over a hand-off: no third proposal" \
  "$(jq -r '[.events[] | select(.kind == "handoff_proposed")] | length' "$tmp/log.json")" "2"
expect "the thread is blocked on the checkpoint" "$(wait_state "$thread" blocked)" "blocked"

echo "== the person continues the checkpoint"
expect "decideCheckpoint continue answers with the number" \
  "$(rpc decideCheckpoint threadId="$thread" checkpoint:=1 body:='{"decision":"continue"}' 2>"$tmp/err" | jq -r '"\(.checkpoint) \(.decision)"')" "1 continue"
expect "the thread ends done: the floor is the person's" "$(wait_state "$thread" "done")" "done"
log "$thread"
expect "the person's answer is the second team_checkpoint, with a decision" \
  "$(jq -r '[.events[] | select(.kind == "team_checkpoint")] | map(if .data.decision != null then "decided" else "asked" end) | join(",")' "$tmp/log.json")" "asked,decided"

echo "== who ran what"
expect "turns started, in order" "$(members_of turn_started | tr '\n' ',')" "planner,writer,reviewer,"
expect "turns finished, in order" "$(members_of turn_finished | tr '\n' ',')" "planner,writer,reviewer,"
expect "two hand-offs decided, both by approve" \
  "$(jq -r '[.events[] | select(.kind == "handoff_decided") | .data.decision | if type == "object" then .kind else . end] | join(",")' "$tmp/log.json")" "approve,approve"
texts=$(mock_texts)
for m in planner writer reviewer; do
  expect "the mock got exactly one message for @$m" "$(printf '%s\n' "$texts" | grep -c "You are @$m,")" "1"
done
expect "a member is told only its hand-off note: the reviewer got the writer's, not the planner's" \
  "$(printf '%s\n' "$texts" | grep 'You are @reviewer,' | grep -c 'Check the draft for tone and accuracy')" "1"

# --- the AG-UI stream: what a client draws -----------------------------------------------------------------------------
echo "== the AG-UI stream"
rpc_events connectThread threadId="$thread" mode=run 2>/dev/null | jq -s '.' >"$tmp/frames.json" 2>/dev/null || echo '[]' >"$tmp/frames.json"
expect "the vymalo.team card names the lead and the three members" \
  "$(jq -r '[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.team")] | last | .content | "\(.lead) \([.members[].name] | join(","))"' "$tmp/frames.json")" \
  "planner planner,writer,reviewer"
expect "each member's card line names its agent" \
  "$(jq -r '[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.team")] | last | .content.members | map(.agent) | join(",")' "$tmp/frames.json")" \
  "mock-team-planner,mock-team-writer,mock-team-reviewer"
expect "the vymalo.handoff cards are proposals 1 and 2" \
  "$(jq -r '[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.handoff") | .content.proposal] | unique | join(",")' "$tmp/frames.json")" "1,2"
expect "hand-off card 1 ends approved" \
  "$(jq -r '[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .messageId == "handoff-1")] | last | .content.state' "$tmp/frames.json")" "approved"
expect "the vymalo.checkpoint card ends continued, and names the reviewer" \
  "$(jq -r '[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .messageId == "checkpoint-1")] | last | .content | "\(.state) \(.member)"' "$tmp/frames.json")" "continued reviewer"
# The stream is read to the first interrupt only: it holds the lead's turn and the cards, and not the later members' turns, and the words of
# the lead carry no `vymalo.member`. The example stops at the last step that works; the rest is an owner question in the pull request.
echo "     member frames: $(jq -c '[.[] | select(.type == "SUBAGENT_STARTED" or (.type == "TEXT_MESSAGE_START" and .role == "assistant")) | {t: .type, name: (.name // null), member: (.metadata["vymalo.member"] // null)}]' "$tmp/frames.json" | head -c 1500)"
expect "the lead's turn is a subagent that carries vymalo.member planner" \
  "$(jq -r '[.[] | select(.type == "SUBAGENT_STARTED") | .metadata["vymalo.member"] // empty] | first // ""' "$tmp/frames.json")" "planner"
log "$thread"
# The kind that holds a member's words is not asserted: the line below says which kinds do, for whoever reads a run.
echo "     kinds that hold the members' words: $(jq -c '[.events[] | select(.data | tojson | test("Plan: write the notes|Draft: Version 2|Review: the draft")) | .kind] | unique' "$tmp/log.json")"
for w in "Plan: write the notes" "Draft: Version 2" "Review: the draft"; do
  if jq -e --arg w "$w" '[.events[] | select(.data | tojson | contains($w))] | length >= 1' "$tmp/log.json" >/dev/null 2>&1; then
    ok "the log holds the words that start '$w'"
  else
    bad "the log does not hold the words that start '$w'"
  fi
done
expect "the person's own message carries no member" \
  "$(jq -r '[.[] | select(.type == "TEXT_MESSAGE_START" and .role == "user") | .metadata["vymalo.member"] // empty] | length' "$tmp/frames.json")" "0"

# --- clean up ----------------------------------------------------------------------------------------------------------
rev=$(rpc getTeam teamId="$team_id" 2>/dev/null | jq -r '.revision // empty')
if rpc deleteTeam teamId="$team_id" revision="$rev" >/dev/null 2>&1; then ok "deleteTeam removes the preset"; else bad "deleteTeam failed"; fi
expect "the thread keeps its team when the preset is gone (it holds a copy)" \
  "$(export_json "$thread" 2>/dev/null | jq -r '[.events[] | select(.kind == "team_formed")] | length')" "1"

finish
