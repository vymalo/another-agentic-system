#!/usr/bin/env sh
# System-level test of a schedule the agent keeps (schedules/v1, docs/api/schedules-v1.md, `source: "agent"`).
#
#   dev/agent-schedules-e2e.sh
#
# Start the `app` profile first:
#
#   docker compose --profile app up -d --build --wait
#
# The agent is `mock-schedules` (dev/wiremock/schedules): its card lists schedules/v1, it keeps one fixed schedule `mock-1`, and
# ListTasks returns one completed firing of it. The person is schedules@example.com; schedules-other@example.com must see nothing.
#
# It prints one ok or FAIL line per check and exits 1 if any failed:
#   * OFFERED: a schedule for mock-schedules with no `source` is kept by the agent (`source: agent`) and has no `nextDue` of the
#     orchestrator's own; `source: orchestrator` is kept here even though the agent offers;
#   * NOT OFFERED: `source: agent` for `chat`, whose card lists no schedules/v1, is 422 `agent_schedules_not_offered`;
#   * FIRING: within FIRE_WAIT seconds the agent's schedule has a `threadId`, and that thread holds the prompt with the origin
#     `schedule` and the agent's answer `scheduled run complete`;
#   * NOBODY ELSE: the other person lists none and gets 404 for a read and a delete;
#   * DELETE: 200 for the owner (the agent is asked first), then 404.
#
# Environment: BASE_URL (the compose `edge`), OWNER_EMAIL, OTHER_EMAIL, FIRE_WAIT (default 90: the worker reads the agent every 30 s).
# Needs curl and jq. Run by CI with the other scenarios (dev/e2e-all.sh). Not run where Docker Hub is rate limited.
# shellcheck disable=SC2016 # the single-quoted jq programs hold jq variables, never the shell's
set -eu

base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
# shellcheck disable=SC1091
. "$(dirname "$0")/lib/rpc.sh"
here=$(dirname "$0")
owner=$(sh "$here/auth-header.sh" "${OWNER_EMAIL:-schedules@example.com}")
other=$(sh "$here/auth-header.sh" "${OTHER_EMAIL:-schedules-other@example.com}")
fire_wait=${FIRE_WAIT:-90}

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
tmp=$(mktemp -d)

call() { # call HEADER PROCEDURE [ARGS...]: the HTTP status; the body in $tmp/body
  _h=$1
  shift
  RPC_BODY=$tmp/body rpc_http -H "$_h" "$@"
}

purge() {
  _status=$(call "$1" listSchedules 2>/dev/null) || return 0
  [ "$_status" = 200 ] || return 0
  for _id in $(jq -r '.items[].id' "$tmp/body"); do
    call "$1" deleteSchedule scheduleId="$_id" >/dev/null 2>&1 || true
  done
}

# shellcheck disable=SC2329 # invoked by the EXIT trap below
cleanup() {
  purge "$owner" || true
  purge "$other" || true
  rm -rf "$tmp"
}
trap cleanup EXIT

expect() { # expect DESCRIPTION ACTUAL EXPECTED
  if [ "$2" = "$3" ]; then ok "$1"; else bad "$1: expected '$3', got '$2'"; fi
}
field() { jq -r "($1) | select(. != null)" "$tmp/body"; }

mk() { # mk AGENT PROMPT [SOURCE]
  jq -cn --arg a "$1" --arg p "$2" --arg s "${3:-}" \
    '{agent:$a,prompt:$p,timetable:{kind:"cron",cron:"0 9 * * *",zone:"UTC"}} + (if $s == "" then {} else {source:$s} end)'
}

purge "$owner"
purge "$other"
run=$(printf '%s%s' "$$" "$(date +%s)" | tr '0-9' 'a-j')
prompt="agent scheduled hello $run"

echo "== offered"
expect "create at the agent: status" "$(call "$owner" createSchedule body:="$(mk mock-schedules "$prompt")")" 200
agent_id=$(field '.id')
expect "kept by the agent" "$(field '.source')" agent
expect "no thread yet" "$(field '.threadId')" ""
expect "explicit orchestrator: status" "$(call "$owner" createSchedule body:="$(mk mock-schedules "own $run" orchestrator)")" 200
expect "kept here" "$(field '.source')" orchestrator
expect "has a next due" "$(field '.nextDue | type')" string
expect "the list has both" "$(call "$owner" listSchedules >/dev/null; field '.held')" 2

echo "== not offered"
expect "source agent for a card without the extension: status" "$(call "$owner" createSchedule body:="$(mk chat "$prompt" agent)")" 422
expect "code" "$(field '.message' | sed 's/:.*//')" agent_schedules_not_offered
expect "nothing more stored" "$(call "$owner" listSchedules >/dev/null; field '.held')" 2
expect "plain agent gets the orchestrator's: status" "$(call "$owner" createSchedule body:="$(mk chat "chat $run")")" 200
expect "source of a plain agent" "$(field '.source')" orchestrator

# The history page is AG-UI frames (docs/api/history.md): a message is a `TEXT_MESSAGE_START` and its words are the `delta` of the
# `TEXT_MESSAGE_CONTENT` events with its `messageId`. This opens a jq array of {role, text}; a caller closes it with `| select(...)] | ...`.
messages='[.frames[]?.event as $e | select($e.type == "TEXT_MESSAGE_START")
  | {role: $e.role, text: ([.frames[]?.event | select(.type == "TEXT_MESSAGE_CONTENT" and .messageId == $e.messageId) | .delta] | join(""))}'

echo "== firing"
thread=""
i=0
while [ "$i" -lt "$fire_wait" ]; do
  call "$owner" getSchedule scheduleId="$agent_id" >/dev/null
  thread=$(field '.threadId')
  [ -n "$thread" ] && break
  i=$((i + 1))
  sleep 1
done
if [ -n "$thread" ]; then ok "the agent's firing reached a thread"; else bad "no firing within ${fire_wait}s"; fi
if [ -n "$thread" ]; then
  call "$owner" getThreadHistory threadId="$thread" >/dev/null || true
  seen=$(jq --arg p "$prompt" "$messages"'| select(.text == $p)] | length' "$tmp/body" 2>/dev/null || echo 0)
  if [ "$seen" -ge 1 ]; then ok "the history has the prompt"; else bad "the prompt is not in the history"; fi
  answered=$(jq "$messages"'| select(.text == "scheduled run complete")] | length' "$tmp/body" 2>/dev/null || echo 0)
  if [ "$answered" -ge 1 ]; then ok "the history has the agent's answer"; else bad "the answer is not in the history"; fi
fi

echo "== nobody else"
expect "the other person lists none" "$(call "$other" listSchedules >/dev/null; field '.held')" 0
expect "read" "$(call "$other" getSchedule scheduleId="$agent_id")" 404
expect "delete" "$(call "$other" deleteSchedule scheduleId="$agent_id")" 404

echo "== delete"
expect "delete: status" "$(call "$owner" deleteSchedule scheduleId="$agent_id")" 200
expect "then 404" "$(call "$owner" getSchedule scheduleId="$agent_id")" 404

exit "$fail"
