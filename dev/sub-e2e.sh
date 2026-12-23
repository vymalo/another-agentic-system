#!/usr/bin/env sh
# System-level test of the owner-key move on the API (ANR-1525, ANR-1517, ANR-Q181 "Migrate to sub"): a person's data is
# created under the e-mail claim, the map is loaded, `orchestrator owners migrate` moves every owner to the identity
# provider's `sub`, the orchestrator is restarted with `auth.jwt.userClaim: sub`, and the same person finds their threads,
# prompt library, MCP servers and usage ledger, while another person sees none of it.
#
#   dev/sub-e2e.sh
#
# Start the `app` profile first (the coder image is about 2.9 GB, linux/amd64 only; the `chat` agent runs from the same
# image):
#
#   docker compose --profile app up -d --build --wait
#
# The mock issuer (`dev/mock-oidc`) gives every user a stable `sub` (`mock-` and the first 16 hex of the SHA-256 of the
# e-mail, `server.mjs`'s `subjectOf`), and `dev/auth-header.sh` asks for a token for an e-mail: the token carries both the
# `sub` and the `email`, so the same token authenticates the person before and after the claim changes. The script computes
# each `sub` the same way.
#
# It needs `docker compose` on the machine that runs the stack (it stops the orchestrator, runs the move, restarts it on a
# copy of the stack's own configuration with `auth.jwt.userClaim: sub`, and puts it back): it exits 77, a skip, when there
# is none.
#
# It prints one ok or FAIL line per check and exits 1 if any failed:
#   * as dev@example.com: one thread (the chat agent answers "hi") and its usage; as prompts@example.com: one prompt; as
#     tool-maker@example.com: one MCP server that wants nothing; as someone-else@example.com: one thread;
#   * the map holds every owner of the database (other scenarios' people too);
#   * `orchestrator owners report` says the map is complete and `orchestrator owners migrate` moves the rows (exit 0);
#   * restarted with `userClaim: sub`: dev finds the thread and the same usage, prompts finds the prompt, tool-maker finds
#     the server, someone-else finds their thread, and neither sees the other's thread;
#   * the thread's title and messages are the same before and after.
# Exit status 0 when every check passed. It passes once per database: when an owner is already a mock `sub`, an earlier run
# moved the owners, and it exits 77, a skip (`docker compose --profile app down -v` starts again).
#
# Environment (defaults match compose.yaml on one machine):
#   BASE_URL   http://127.0.0.1:${EDGE_PORT:-8080}, the compose `edge` (ADR 0033)
#   TIMEOUT    120    seconds to wait for a thread to stop

set -u
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)

base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
# shellcheck disable=SC1091
. "$(dirname "$0")/lib/rpc.sh"
timeout=${TIMEOUT:-120}

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
finish() {
  if [ "$fail" -eq 0 ]; then echo "sub e2e passed"; else echo "sub e2e FAILED"; exit 1; fi
}

if ! command -v docker >/dev/null 2>&1 || ! docker compose version >/dev/null 2>&1; then
  echo "SKIP  docker compose is not available here: this scenario restarts the orchestrator under another claim." >&2
  exit 77
fi

tmp=$(mktemp -d)
chmod a+rx "$tmp" # the override mounts a file of it into the orchestrator's container, which does not run as this user
restart_needed=0

compose() { docker compose -f "$root/compose.yaml" --profile app "$@"; }
compose_sub() { docker compose -f "$root/compose.yaml" -f "$tmp/compose.sub.yaml" --profile app "$@"; }

cleanup() {
  status=$?
  trap - EXIT INT TERM
  if [ "$restart_needed" = 1 ]; then
    restart_needed=0
    compose up -d --no-build --no-deps --wait --wait-timeout 180 orchestrator >/dev/null 2>&1 ||
      echo "could not put the orchestrator back on its own configuration: run: docker compose --profile app up -d --no-build --no-deps orchestrator" >&2
  fi
  rm -rf "$tmp"
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

uuid() { python3 -c 'import os,time;m=time.time_ns()//1000000;print("%08x-%04x-7%03x-%04x-%012x"%(m>>16,m&65535,int.from_bytes(os.urandom(2),"big")&4095,32768|int.from_bytes(os.urandom(2),"big")&16383,int.from_bytes(os.urandom(6),"big")))' 2>/dev/null || { echo 'uuid: python3 is missing, so this is a v4 id and recent will not be creation order' >&2; cat /proc/sys/kernel/random/uuid 2>/dev/null || uuidgen | tr 'A-F' 'a-f'; }; }

# subject_of EMAIL: the mock issuer's stable `sub` for an address (`dev/mock-oidc/server.mjs`, `subjectOf`).
subject_of() {
  python3 -c 'import hashlib,sys;print("mock-"+hashlib.sha256(sys.argv[1].encode()).hexdigest()[:16])' "$1" 2>/dev/null ||
    { echo "subject_of: python3 is required" >&2; exit 2; }
}

expect() { # expect DESCRIPTION ACTUAL EXPECTED
  if [ "$2" = "$3" ]; then ok "$1"; else bad "$1: expected '$3', got '$2'"; fi
}

call() { # call HEADER PROCEDURE [ARGS...]: the HTTP status of the call; the body in $tmp/body
  _h=$1
  shift
  RPC_BODY=$tmp/body rpc_http -H "$_h" "$@"
}

field() { jq -r "$1" "$tmp/body" 2>/dev/null || echo unreadable; }

say() { # say AGENT THREAD TEXT: one run (a message), to its end
  _input=$(jq -n --arg thread "$2" --arg run "$(uuid)" --arg msg "$(uuid)" --arg text "$3" '{
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [{id: $msg, role: "user", content: $text}], forwardedProps: {}}')
  rpc_frames_code "$tmp/run.frames" -t "$timeout" -H "$4" runAgent agentId="$1" body:="$_input" 2>"$tmp/err"
}

wait_state() { # wait_state THREAD [HEADER]: the thread's state once it stops moving
  _h=${2:-$h_dev}
  _deadline=$(( $(date +%s) + timeout ))
  _state=
  while :; do
    _state=$(rpc -H "$_h" getThread threadId="$1" 2>/dev/null | jq -r '.state // empty' 2>/dev/null || true)
    case $_state in done | blocked | failed | cancelled) break ;; esac
    if [ "$(date +%s)" -ge "$_deadline" ]; then break; fi
    sleep 1
  done
  echo "$_state"
}

psql() { # psql SQL: run it on the stack's database
  # shellcheck disable=SC2016
  compose exec -T postgres sh -c 'psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -v ON_ERROR_STOP=1 -tAc "$1"' sh "$1"
}

# An owner that is already a `sub` must not be mapped again (that would move it to the `sub` of a `sub`), and the move
# refuses a map that leaves it out: so a second run on one database stops here, before it writes anything.
if compose run --rm --no-deps orchestrator owners report 2>/dev/null |
  jq -e '[.unmapped[]?.owner | select(test("^mock-[0-9a-f]{16}$"))] | length > 0' >/dev/null 2>&1; then
  echo "SKIP  the owners of this database are already subs (an earlier run moved them): docker compose --profile app down -v" >&2
  exit 77
fi

h_dev=$(sh "$here/auth-header.sh" dev@example.com)
h_other=$(sh "$here/auth-header.sh" someone-else@example.com)
h_prompts=$(sh "$here/auth-header.sh" prompts@example.com)
h_tool=$(sh "$here/auth-header.sh" tool-maker@example.com)

# --- the person's data, under the e-mail claim ---------------------------------------------------------------
dev_thread=$(uuid)
code=$(say chat "$dev_thread" "hi" "$h_dev")
expect "dev: runAgent chat answers 200" "$code" "200"
expect "dev: the thread ends done" "$(wait_state "$dev_thread" "$h_dev")" "done"
dev_title=$(rpc -H "$h_dev" getThread threadId="$dev_thread" 2>/dev/null | jq -r '.title // empty' 2>/dev/null || true)
dev_messages=$(export_json "$dev_thread" -H "$h_dev" 2>/dev/null | jq -r '[.events[] | select(.kind == "agent_message") | .data.text] | join("\n")' 2>/dev/null || true)
# shellcheck disable=SC2015
[ -n "$dev_title" ] && ok "dev: the thread has a title" || bad "dev: the thread has no title"

other_thread=$(uuid)
code=$(say chat "$other_thread" "hi" "$h_other")
expect "someone-else: runAgent chat answers 200" "$code" "200"
expect "someone-else: the thread ends done" "$(wait_state "$other_thread" "$h_other")" "done"

prompt=$(jq -n --arg name "owner-move-$(uuid | cut -c1-8)" '{
  name: $name, title: "Review", description: "Review a pull request",
  body: "Review this PR for {{focus}} at depth {{depth}}.",
  variables: [
    {id: "focus", question: "Focus?", type: "select", options: [{value: "security", label: "Security"}, {value: "speed", label: "Speed"}]},
    {id: "depth", question: "Depth?", type: "scale", to: 5}
  ]}')
# A success is 200 whatever the route answered (createPrompt and createUserToolServer were 201).
expect "prompts: createPrompt answers 200 (201 on the route)" "$(call "$h_prompts" createPrompt body:="$prompt")" "200"
prompt_id=$(field .id)
case "$prompt_id" in
  p-*) ok "prompts: the prompt is created" ;;
  *) bad "prompts: no prompt id (the answer was: $(head -c 200 "$tmp/body"))" ;;
esac

server=$(jq -n '{name: "Owner move", url: "http://mock-mcp-search:8080/mcp", auth: {kind: "none"}}')
expect "tool-maker: createUserToolServer answers 200 (201 on the route)" "$(call "$h_tool" createUserToolServer body:="$server")" "200"
server_id=$(field .id)
case "$server_id" in
  u-*) ok "tool-maker: the server is created" ;;
  *) bad "tool-maker: no server id (the answer was: $(head -c 200 "$tmp/body"))" ;;
esac

expect "dev: getMyUsage answers 200" "$(call "$h_dev" getMyUsage)" "200"
tasks_before=$(field .tasks)
# shellcheck disable=SC2015
[ -n "$tasks_before" ] && ok "dev: the usage ledger counts $tasks_before task(s) before the move" || bad "dev: no usage before the move"

# --- the map, and the move ------------------------------------------------------------------------------------
# The database may hold the people of every scenario that ran before this one (dev/e2e-all.sh runs them on one stack),
# and the move refuses an incomplete map: the map takes the four people of this scenario and every other owner that the
# report names as unmapped.
others=$(compose run --rm --no-deps orchestrator owners report 2>/dev/null | jq -r '.unmapped[]?.owner' 2>/dev/null | sort -u)
rows=""
seen=""
for email in dev@example.com someone-else@example.com prompts@example.com tool-maker@example.com $others; do
  case " $seen " in *" $email "*) continue ;; esac
  seen="$seen $email"
  rows="$rows${rows:+, }('$email', '$(subject_of "$email")')"
done
# shellcheck disable=SC2015
psql "INSERT INTO owner_sub_map (email, sub) VALUES $rows ON CONFLICT DO NOTHING" >/dev/null 2>"$tmp/err" &&
  ok "the map holds the four people and every other owner" || bad "the map could not be loaded: $(cat "$tmp/err")"

report=$(compose run --rm --no-deps orchestrator owners report 2>"$tmp/err")
code=$?
expect "owners report exits 0 (the map is complete)" "$code" "0"
expect "the report is complete" "$(printf '%s' "$report" | jq -r '.complete' 2>/dev/null)" "true"

compose stop orchestrator >/dev/null 2>&1 || true
moved=$(compose run --rm --no-deps orchestrator owners migrate 2>"$tmp/err")
code=$?
expect "owners migrate exits 0" "$code" "0"
moved_total=$(printf '%s' "$moved" | jq -r '.total' 2>/dev/null || echo 0)
# shellcheck disable=SC2015
[ "$moved_total" -gt 0 ] 2>/dev/null && ok "owners migrate moved $moved_total row(s)" || bad "owners migrate moved nothing: $moved"

# --- the same people, under the sub claim ---------------------------------------------------------------------
awk '/^    audiences: \[dev-chat\]$/ { print; print "    userClaim: sub"; next } { print }' \
  "$root/dev/orchestrator.yaml" >"$tmp/orchestrator.sub.yaml"
# shellcheck disable=SC2015
grep -q "userClaim: sub" "$tmp/orchestrator.sub.yaml" &&
  ok "the copy of the configuration reads the sub" || bad "the copy has no userClaim: sub"
chmod a+r "$tmp/orchestrator.sub.yaml"
# The MCP tokens file names a person too: with `userClaim: sub` its user must be the sub (ADR 0108, ANR-1163), not an address.
sed "s|^- user: dev@example.com$|- user: $(subject_of dev@example.com)|" "$root/dev/mcp-tokens.yaml" >"$tmp/mcp-tokens.sub.yaml"
# shellcheck disable=SC2015
grep -q "^- user: $(subject_of dev@example.com)$" "$tmp/mcp-tokens.sub.yaml" &&
  ok "the copy of the MCP tokens file names the sub" || bad "the MCP tokens copy still names an address"
chmod a+r "$tmp/mcp-tokens.sub.yaml"
cat >"$tmp/compose.sub.yaml" <<EOF
# Generated by dev/sub-e2e.sh: the orchestrator's configuration mounted where the stack's own file is, reading the sub.
services:
  orchestrator:
    volumes:
      - "$tmp/orchestrator.sub.yaml:/etc/orchestrator/config.yaml:ro"
      - "$tmp/mcp-tokens.sub.yaml:/etc/orchestrator/mcp-tokens.yaml:ro"
EOF
restart_needed=1
# shellcheck disable=SC2015
compose_sub up -d --no-build --no-deps --wait --wait-timeout 180 orchestrator >/dev/null 2>"$tmp/err" &&
  ok "the orchestrator restarted with auth.jwt.userClaim: sub" || bad "the orchestrator did not restart: $(tail -3 "$tmp/err")"

expect "dev: getMe answers 200 under the sub" "$(call "$h_dev" getMe)" "200"
expect "dev: the principal is the sub" "$(field .user)" "$(subject_of dev@example.com)"

expect "dev: listThreads answers 200" "$(call "$h_dev" listThreads)" "200"
ids=$(jq -r '[.[].id] | join(" ")' "$tmp/body" 2>/dev/null || true)
case " $ids " in
  *" $dev_thread "*) ok "dev: the thread is still theirs" ;;
  *) bad "dev: the thread is gone (the list holds: ${ids:-none})" ;;
esac
case " $ids " in
  *" $other_thread "*) bad "dev: someone-else's thread is in dev's list" ;;
  *) ok "dev: someone-else's thread is not in dev's list" ;;
esac
expect "dev: the title is unchanged" "$(rpc -H "$h_dev" getThread threadId="$dev_thread" 2>/dev/null | jq -r '.title // empty')" "$dev_title"
expect "dev: the messages are unchanged" \
  "$(export_json "$dev_thread" -H "$h_dev" 2>/dev/null | jq -r '[.events[] | select(.kind == "agent_message") | .data.text] | join("\n")')" "$dev_messages"

expect "someone-else: listThreads answers 200" "$(call "$h_other" listThreads)" "200"
ids=$(jq -r '[.[].id] | join(" ")' "$tmp/body" 2>/dev/null || true)
case " $ids " in
  *" $other_thread "*) ok "someone-else: the thread is still theirs" ;;
  *) bad "someone-else: the thread is gone (the list holds: ${ids:-none})" ;;
esac
case " $ids " in
  *" $dev_thread "*) bad "someone-else: dev's thread is in their list" ;;
  *) ok "someone-else: dev's thread is not in their list" ;;
esac

expect "prompts: listPrompts scope=mine answers 200" "$(call "$h_prompts" listPrompts scope=mine)" "200"
expect "prompts: the prompt is still theirs" \
  "$(jq -r --arg id "$prompt_id" '[.items[] | select(.id == $id)] | length' "$tmp/body" 2>/dev/null)" "1"

expect "tool-maker: listUserToolServers answers 200" "$(call "$h_tool" listUserToolServers)" "200"
expect "tool-maker: the server is still theirs" \
  "$(jq -r --arg id "$server_id" '[.servers[] | select(.id == $id)] | length' "$tmp/body" 2>/dev/null)" "1"

expect "dev: getMyUsage answers 200 under the sub" "$(call "$h_dev" getMyUsage)" "200"
expect "dev: the usage ledger counts the same tasks" "$(field .tasks)" "$tasks_before"

finish
