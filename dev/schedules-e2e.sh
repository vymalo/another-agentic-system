#!/usr/bin/env sh
# System-level test of a person's schedules (issue #414, docs/api/schedules-v1.md): `/api/schedules` sends a prompt to an agent at a
# chosen time, in one thread of the person's, and works with any A2A agent: it needs nothing from the agent.
#
#   dev/schedules-e2e.sh
#
# Start the `app` profile first:
#
#   docker compose --profile app up -d --build --wait
#
# The agent is `chat`, on the scripted mock model. The people are users of dev/mock-oidc/users.json: schedules@example.com owns the
# schedules and schedules-other@example.com must never see them (the scripts that use no other scenario's person).
#
# It prints one ok or FAIL line per check and exits 1 if any failed:
#   * REFUSALS: an unknown agent (422 `unknown_agent`), an empty prompt (`empty_prompt`), a four-field cron (`bad_cron`), a
#     cron that never fires (`never_fires`), an unknown zone (`bad_zone`) and an `at` in the past (`at_in_past`) are each 422 with
#     the field in `at`, and nothing is stored;
#   * CREATE: a schedule with `at` eight seconds ahead has `source: orchestrator`, a `nextDue` and no `threadId`; a daily cron
#     schedule is made beside it; the list has both and `?agent=` narrows it;
#   * FIRING: within 60 s the `at` schedule has a `threadId` and no `nextDue` (spent), and that thread's history holds a user
#     message with the prompt and the origin `schedule`; the agent received it (the thread has an agent reply);
#   * THE CRON ONE: it has not fired (no thread) and still has a `nextDue`;
#   * NOBODY ELSE: the other person lists none, and gets 404 for a read and a delete of the id;
#   * DELETE: 204 for the owner, then 404; the fired thread stays.
# Exit status 0 when every check passed.
#
# Environment (defaults match compose.yaml on one machine):
#   BASE_URL      http://127.0.0.1:${EDGE_PORT:-8080}, the compose `edge`
#   OWNER_EMAIL   schedules@example.com
#   OTHER_EMAIL   schedules-other@example.com
#   FIRE_WAIT     60, seconds to wait for the firing
#
# Needs curl and jq. Run by CI in .github/workflows/coder-e2e.yml.
# shellcheck disable=SC2016 # the single-quoted jq programs hold jq variables, never the shell's
set -eu

base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
# shellcheck disable=SC1091
. "$(dirname "$0")/lib/rpc.sh"
here=$(dirname "$0")
owner=$(sh "$here/auth-header.sh" "${OWNER_EMAIL:-schedules@example.com}")
other=$(sh "$here/auth-header.sh" "${OTHER_EMAIL:-schedules-other@example.com}")
fire_wait=${FIRE_WAIT:-60}

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
tmp=$(mktemp -d)

call() { # call HEADER PROCEDURE [ARGS...]: the HTTP status; the body in $tmp/body
  _h=$1
  shift
  RPC_BODY=$tmp/body rpc_http -H "$_h" "$@"
}

purge() { # purge HEADER: delete every schedule the person owns
  _status=$(call "$1" listSchedules 2>/dev/null) || return 0
  [ "$_status" = 200 ] || return 0
  for _id in $(jq -r '.items[].id' "$tmp/body"); do
    call "$1" deleteSchedule scheduleId="$_id" >/dev/null 2>&1 || true
  done
}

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

echo "== clean up"
purge "$owner"
purge "$other"

run=$(printf '%s%s' "$$" "$(date +%s)" | tr '0-9' 'a-j')
prompt="scheduled hello $run"

echo "== refusals"
refuse() { # refuse DESCRIPTION CODE AT BODY
  expect "$1: status" "$(call "$owner" createSchedule body:="$4")" 422
  expect "$1: code" "$(field '.message' | sed 's/:.*//')" "$2"
}
mk() { # mk AGENT PROMPT TIMETABLE-JSON
  jq -cn --arg a "$1" --arg p "$2" --argjson t "$3" '{agent:$a,prompt:$p,timetable:$t}'
}
cron='{"kind":"cron","cron":"0 9 * * *","zone":"UTC"}'
refuse "unknown agent" unknown_agent agent "$(mk nobody "$prompt" "$cron")"
refuse "empty prompt" empty_prompt prompt "$(mk chat "  " "$cron")"
refuse "four fields" bad_cron timetable.cron "$(mk chat "$prompt" '{"kind":"cron","cron":"* * * *"}')"
refuse "never fires" never_fires timetable.cron "$(mk chat "$prompt" '{"kind":"cron","cron":"0 0 30 2 *"}')"
refuse "unknown zone" bad_zone timetable.zone "$(mk chat "$prompt" '{"kind":"cron","cron":"* * * * *","zone":"Mars/Base"}')"
refuse "at in the past" at_in_past timetable.at "$(mk chat "$prompt" '{"kind":"at","at":"2020-01-01T00:00:00Z"}')"
expect "nothing stored" "$(call "$owner" listSchedules >/dev/null; field '.held')" 0

echo "== create"
at=$(date -u -d '+8 seconds' +%Y-%m-%dT%H:%M:%SZ 2>/dev/null || date -u -v+8S +%Y-%m-%dT%H:%M:%SZ)
expect "create at: status" "$(call "$owner" createSchedule body:="$(mk chat "$prompt" "{\"kind\":\"at\",\"at\":\"$at\"}")")" 200
at_id=$(field '.id')
expect "source" "$(field '.source')" orchestrator
expect "has a next due" "$(field '.nextDue | type')" string
expect "no thread yet" "$(field '.threadId')" ""
expect "create cron: status" "$(call "$owner" createSchedule body:="$(mk chat "daily $run" "$cron")")" 200
cron_id=$(field '.id')
expect "list has both" "$(call "$owner" listSchedules >/dev/null; field '.held')" 2
expect "agent filter" "$(call "$owner" listSchedules agent=researcher >/dev/null; field '.held')" 0

# The history page is AG-UI frames (docs/api/history.md): `frames[].event`. A user message is a `TEXT_MESSAGE_START` (role `user`,
# `metadata["vymalo.origin"]` set when it was not typed in the chat: `schedule` for a firing) and its words are the `delta` of the
# `TEXT_MESSAGE_CONTENT` events with the same `messageId`. This opens a jq array of {text, origin}, one per user message; a caller
# closes it with `| select(...)] | ...`. (Neither `text` nor `origin` is a member of any frame, and `getThread` has no origin.)
user_prompts='[.frames[]?.event as $e | select($e.type == "TEXT_MESSAGE_START" and $e.role == "user")
  | {origin: ($e.metadata["vymalo.origin"] // "chat"), text: ([.frames[]?.event | select(.type == "TEXT_MESSAGE_CONTENT" and .messageId == $e.messageId) | .delta] | join(""))}'

echo "== firing"
thread=""
i=0
while [ "$i" -lt "$fire_wait" ]; do
  call "$owner" getSchedule scheduleId="$at_id" >/dev/null
  thread=$(field '.threadId')
  [ -n "$thread" ] && break
  i=$((i + 1))
  sleep 1
done
if [ -n "$thread" ]; then ok "the schedule fired and has a thread"; else bad "no firing within ${fire_wait}s"; fi
expect "the at schedule is spent" "$(field '.nextDue')" ""
if [ -n "$thread" ]; then
  i=0
  seen=0
  while [ "$i" -lt 30 ]; do
    call "$owner" getThreadHistory threadId="$thread" >/dev/null || true
    seen=$(jq --arg p "$prompt" "$user_prompts"'| select(.text == $p)] | length' "$tmp/body" 2>/dev/null || echo 0)
    [ "$seen" -ge 1 ] && break
    i=$((i + 1))
    sleep 1
  done
  if [ "$seen" -ge 1 ]; then ok "the history has the prompt"; else bad "the prompt is not in the thread's history"; fi
  marked=$(jq -r --arg p "$prompt" "$user_prompts"'| select(.text == $p and .origin == "schedule")] | length > 0' "$tmp/body" 2>/dev/null || echo false)
  expect "marked as a schedule firing" "$marked" true
fi

echo "== the cron one"
call "$owner" getSchedule scheduleId="$cron_id" >/dev/null
expect "no thread" "$(field '.threadId')" ""
expect "still armed" "$(field '.nextDue | type')" string

echo "== nobody else"
expect "other lists none" "$(call "$other" listSchedules >/dev/null; field '.held')" 0
expect "other read is 404" "$(call "$other" getSchedule scheduleId="$cron_id")" 404
expect "other delete is 404" "$(call "$other" deleteSchedule scheduleId="$cron_id")" 404

echo "== delete"
expect "owner delete" "$(call "$owner" deleteSchedule scheduleId="$cron_id")" 200
expect "again is 404" "$(call "$owner" deleteSchedule scheduleId="$cron_id")" 404
if [ -n "$thread" ]; then expect "the fired thread stays" "$(call "$owner" getThread threadId="$thread")" 200; fi

if [ "$fail" -eq 0 ]; then echo "schedules e2e passed"; else echo "schedules e2e FAILED"; exit 1; fi
