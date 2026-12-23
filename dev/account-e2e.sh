#!/usr/bin/env sh
# System-level test of deleting an account (ADR 0098, issue 294): `deleteAccount` erases everything of one person, in every place
# the system keeps it, touches nobody else, and is refused while a job of theirs works.
#
#   dev/account-e2e.sh
#
# Start the `app` profile first (the coder image is about 2.9 GB, linux/amd64 only; the `chat` agent runs from the same image):
#
#   docker compose --profile app up -d --build --wait
#
# The people are users of dev/mock-oidc/users.json. `eraser@example.com` and `eraser-2@example.com` hold the role `eraser` of
# dev/orchestrator.yaml (the only role with `account.delete`, and with `tools.user.add` for the server each adds). `someone-else@example.com` and
# `admin@example.com` do not hold `account.delete`. The section `account.erase` of the same file turns the procedure on and names the
# operator's words about the identity provider (`identityNote`). The agents are those of cargo xtask dev e2e delete: `chat` (the scripted `[mock:slow]` keeps
# a task `working`) and `coder-share` (it makes an SVG, a PNG and a JSON file and shares them, so the orchestrator keeps three files under
# `threads/<thread>/` of the artifact volume, ADR 0032). The script speaks AG-UI to start a run, as the web does, and the procedures of
# orchestrator/schema/chat.cstack for the rest: `deleteAccount`, `createUserToolServer`, `listUserToolServers`, `shareThread`,
# `getSharedThread`, `getThread`, `exportThread`, `cancelThread` and `listThreads`.
#
# It prints one ok or FAIL line per check and exits 1 if any failed:
#   * SETUP: `eraser` has three threads (the coder's with three files and a share link that another user opens, a chat, a chat that works), one
#     MCP server with a bearer token sealed in Postgres; `eraser-2` has a thread with three files, a share link and a server of its own;
#   * REFUSED, NOTHING TOUCHED: a person without `account.delete` (`someone-else`, `admin`) is 403, whatever account they name; `eraser-2` naming
#     the account of `eraser` is 404 (not yours) and gets the same answer as for a key that does not exist; a confirmation that is not the key is
#     400 `confirmation_mismatch`; the thread that works is 409 `account_busy`, and the message says how many threads work; after each, every
#     row and every file of `eraser` is where it was;
#   * ERASED: stopped, the thread that worked is `cancelled`, and `deleteAccount` of `eraser` is 200 with `status: erasing`, three threads erased,
#     `notErased` the four closed words (`backups`, `agent_store`, `model_provider`, `identity_provider`) and the operator's `identityNote`. Then
#     `getThread`, `exportThread` and the share link are 404 for everybody, `listThreads` and `listUserToolServers` are empty, the directories of the
#     three threads are gone from the volume (and `thread_purges_pending` is 0), and the database holds no row of `eraser` in `threads`, `events`,
#     `user_tool_servers`, `user_prompts`, `user_team_presets`, `notification_devices`, `account_links` or `usage_tasks`, and the sealed rows
#     of `user_secrets` are back to what they were before `eraser` added a server. A second call is 404. `accounts_erased_total` went up by one;
#   * THE OTHER PERSON: `eraser-2`'s thread still reads, its link still opens, its three files are still in the volume, its server is still listed
#     with its credential, its rows are still in the database, and `someone-else`'s thread is untouched; `eraser-2` naming the erased account is 404;
#   * NO SECRET: the token and the key this run planted are in no answer of the script and in no line of the orchestrator's log.
# Exit status 0 when every check passed.
#
# Not covered here: the GitHub link of ADR 0064. The stack has no `links` section and no GitHub authorisation server, so no person has a link
# to revoke; the revoke, and the 503 when GitHub cannot be reached, are tests of orchestrator/crates/app/tests/account.rs.
#
# Environment (defaults match compose.yaml on one machine):
#   BASE_URL      http://127.0.0.1:${EDGE_PORT:-8080}, the compose `edge`: oauth2-proxy in front of the API (ADR 0033)
#   ORCH_SERVICE  orchestrator, the compose service that serves the API and mounts the artifact volume
#   MOCK_HOST     mock-mcp-search, the one host `userToolServers.egress.allow` of dev/orchestrator.yaml names
#   IDENTITY_NOTE the `account.erase.identityNote` of dev/orchestrator.yaml, which the answer must repeat
#   TIMEOUT       120    seconds to wait for a thread to stop or for the files to go
#
# It reads the artifact volume with a throwaway container of the image of the `postgres` service (the orchestrator's own image is
# distroless and has no shell), the database with `docker compose exec postgres psql` and the metrics through `docker compose exec edge wget`,
# as cargo xtask dev e2e delete and dev/user-tools-e2e.sh do, so it needs docker and a stack started with docker compose from this repository. It erases
# the accounts it makes, `eraser-2`'s at the end. Needs curl and jq (and python3 for a v7 UUID; /proc or uuidgen, which make a v4, are the
# fallback). Verified by CI only, in .github/workflows/coder-e2e.yml; the stack could not be run where this script was written, so it has been
# read and shellchecked, not run.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
service=${ORCH_SERVICE:-orchestrator}
mock_host=${MOCK_HOST:-mock-mcp-search}
note_text=${IDENTITY_NOTE:-Delete your account at the identity provider of this stack, if it has one.}
timeout=${TIMEOUT:-120}

eraser=eraser@example.com
eraser2="eraser-2@example.com"
else_=someone-else@example.com
admin=admin@example.com

# The API wants a bearer token of the mock issuer (ADR 0033): dev/auth-header.sh prints the header line.
id_header=$(sh "$here/auth-header.sh" "$eraser")
# shellcheck disable=SC1091
. "$here/lib/rpc.sh"
h_eraser=$id_header
h_eraser2=$(sh "$here/auth-header.sh" "$eraser2")
h_else=$(sh "$here/auth-header.sh" "$else_")
h_admin=$(sh "$here/auth-header.sh" "$admin")

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
finish() {
  if [ "$fail" -eq 0 ]; then echo "account e2e passed"; else echo "account e2e FAILED"; exit 1; fi
}

tmp=$(mktemp -d)
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT
: >"$tmp/seen"

for tool in curl jq docker; do
  command -v "$tool" >/dev/null 2>&1 || { echo "$tool is required and was not found" >&2; exit 2; }
done

# The secrets this run plants: none of them may be found in an answer or in the log.
stamp=$(date +%s)-$$
secret1="SENTINEL-account-bearer-$stamp-aaaa"
secret2="SENTINEL-account-bearer-$stamp-bbbb"

uuid() { python3 -c 'import os,time;m=time.time_ns()//1000000;print("%08x-%04x-7%03x-%04x-%012x"%(m>>16,m&65535,int.from_bytes(os.urandom(2),"big")&4095,32768|int.from_bytes(os.urandom(2),"big")&16383,int.from_bytes(os.urandom(6),"big")))' 2>/dev/null || { echo 'uuid: python3 is missing, so this is a v4 id' >&2; cat /proc/sys/kernel/random/uuid 2>/dev/null || uuidgen | tr 'A-F' 'a-f'; }; }

expect() { # expect DESCRIPTION ACTUAL EXPECTED
  if [ "$2" = "$3" ]; then ok "$1"; else bad "$1: expected '$3', got '$2'"; fi
}

call() { # call HEADER PROCEDURE [ARGS...]: the HTTP status of the call, the body in $tmp/body (and kept in $tmp/seen: everything the API said)
  _h=$1
  shift
  RPC_BODY=$tmp/body rpc_http -H "$_h" "$@" 2>"$tmp/err" || true
  cat "$tmp/body" >>"$tmp/seen" 2>/dev/null || true
  echo >>"$tmp/seen"
}

state_of() { # state_of HEADER THREAD: the state the API says, or nothing
  rpc -H "$1" getThread threadId="$2" 2>/dev/null | jq -r '.state // empty' 2>/dev/null || true
}

wait_state() { # wait_state HEADER THREAD STATE: within TIMEOUT seconds the API says STATE
  _n=0
  while [ "$(state_of "$1" "$2")" != "$3" ]; do
    _n=$((_n + 1))
    [ "$_n" -lt $((timeout * 2)) ] || return 1
    sleep 0.5
  done
}

run_input() { # run_input THREAD TEXT: the RunAgentInput of a first message
  jq -nc --arg thread "$1" --arg run "$(uuid)" --arg msg "$(uuid)" --arg text "$2" '{
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [{id: $msg, role: "user", content: $text}], forwardedProps: {}}'
}

post_run() { # post_run HEADER AGENT INPUT_FILE OUT_FILE: one run, to its end; prints 200 (the frames are in OUT_FILE), or `refused`
  rpc_frames_code "$4" -t "$timeout" -H "$1" runAgent agentId="$2" body:=@"$3" 2>"$tmp/err"
}

# --- the stack -------------------------------------------------------------------------------------------------------------
agents=$(rpc listAgents | jq -r '[.[].id] | join(" ")')
for a in chat coder-share; do
  case " $agents " in
    *" $a "*) ;;
    *) echo "the agent '$a' is not listed by listAgents: is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
  esac
done
if [ "$(rpc getMe | jq -r '[.permissions[].permission] | index("account.delete") != null')" != true ]; then
  echo "getMe does not list account.delete for $eraser: is dev/orchestrator.yaml the one of ADR 0098 (the role eraser, the section account.erase)?" >&2
  exit 2
fi
if [ "$(rpc -H "$h_else" getMe | jq -r '[.permissions[].permission] | index("account.delete") != null')" != false ]; then
  echo "getMe lists account.delete for $else_: no role but eraser holds it" >&2
  exit 2
fi

container=$(docker compose ps -q "$service" 2>/dev/null | head -n 1)
volume=
if [ -n "$container" ]; then
  volume=$(docker inspect --format '{{range .Mounts}}{{if eq .Destination "/var/lib/orchestrator/artifacts"}}{{.Name}}{{end}}{{end}}' "$container" 2>/dev/null || true)
fi
helper=$(docker inspect --format '{{.Config.Image}}' "$(docker compose ps -q postgres 2>/dev/null | head -n 1)" 2>/dev/null || true)
if [ -z "$volume" ] || [ -z "$helper" ]; then
  echo "cannot find the artifact volume of the compose service '$service' (ORCH_SERVICE) or an image to read it with: is the stack started with docker compose from this repository?" >&2
  exit 2
fi
volume_ls() { # volume_ls DIR: the names under DIR of the artifact root, sorted, one per line; nothing when it is not there
  docker run --rm -v "$volume:/a:ro" --entrypoint ls "$helper" "/a/$1" 2>/dev/null | sort || true
}
files_in() { # files_in THREAD: how many kept files (a 64 hex digit name) the volume holds for the thread
  volume_ls "threads/$1" | grep -Ec '^[0-9a-f]{64}$' || true
}
compose() { docker compose -f "$root/compose.yaml" --profile app "$@"; }
sql() { compose exec -T postgres psql -U postgres -d orch -At -c "$1" 2>/dev/null; }
metric() { # metric NAME: the value of a sample of the orchestrator's /metrics (read from inside the stack, as cargo xtask dev e2e delete does)
  docker compose exec -T edge wget -qO- "http://$service:8080/metrics" 2>/dev/null |
    awk -v name="$1" '$1 == name { print $2; found = 1 } END { if (!found) print "none" }'
}
rows() { # rows OWNER: how many rows of the person the tables that hold their records have, as "threads servers prompts presets devices links usage"
  _o=$1
  sql "select (select count(*) from threads where owner = '$_o'), (select count(*) from user_tool_servers where owner = '$_o'), (select count(*) from user_prompts where owner = '$_o'), (select count(*) from user_team_presets where owner = '$_o'), (select count(*) from notification_devices where owner = '$_o'), (select count(*) from account_links where owner = '$_o'), (select count(*) from usage_tasks where owner = '$_o')" | tr '|' ' ' || echo unreadable
}
events_of() { # events_of THREAD...: how many log events the threads have
  _list=$(printf "'%s'," "$@")
  sql "select count(*) from events where thread_id in (${_list%,})" || echo unreadable
}
sealed() { sql "select count(*) from user_secrets" || echo unreadable; }

# --- clean start: an earlier run that was killed may have left either account behind -----------------------------------------
call "$h_eraser" deleteAccount account="$eraser" confirm="$eraser" >/dev/null
call "$h_eraser2" deleteAccount account="$eraser2" confirm="$eraser2" >/dev/null
sealed_before=$(sealed)
case $sealed_before in '' | unreadable) bad "the table user_secrets cannot be read from the compose postgres"; finish ;; esac

# --- SETUP -----------------------------------------------------------------------------------------------------------------
echo "== two people with threads, files, a link and a server each; a third who stays out of it"
make_files_thread() { # make_files_thread HEADER: a thread of coder-share that ends done with three files; its id on stdout
  _t=$(uuid)
  run_input "$_t" '[mock:share] make me a small chart as an SVG, a picture and a report, and show them to me' >"$tmp/share.json"
  _c=$(post_run "$1" coder-share "$tmp/share.json" "$tmp/share.frames" || true)
  [ "$_c" = 200 ] || echo "the run of coder-share was refused ($_c)" >&2
  wait_state "$1" "$_t" "done" || echo "the thread $_t did not end done" >&2
  echo "$_t"
}
make_chat_thread() { # make_chat_thread HEADER TEXT: a thread of chat that ends done; its id on stdout
  _t=$(uuid)
  run_input "$_t" "$2" >"$tmp/chat.json"
  post_run "$1" chat "$tmp/chat.json" "$tmp/chat.frames" >/dev/null || true
  wait_state "$1" "$_t" "done" || echo "the thread $_t did not end done" >&2
  echo "$_t"
}
add_server() { # add_server HEADER NAME SECRET: a server with a bearer token; its id on stdout
  call "$1" createUserToolServer body:="$(jq -n --arg name "$2" --arg url "http://$mock_host:8080/mcp" --arg secret "$3" \
    '{name: $name, url: $url, auth: {kind: "bearer"}, secret: $secret}')" >/dev/null
  jq -r '.id // empty' "$tmp/body"
}

files1=$(make_files_thread "$h_eraser")
chat1=$(make_chat_thread "$h_eraser" 'hello from the account that will be erased')
expect "eraser's coder thread has three files in the volume" "$(files_in "$files1")" 3
expect "eraser's chat thread is done" "$(state_of "$h_eraser" "$chat1")" "done"
expect "eraser shares the coder thread (200)" "$(call "$h_eraser" shareThread threadId="$files1" body:='{"visibility":"internal"}')" 200
token1=$(jq -r '.url // empty | sub("^.*/s/"; "")' "$tmp/body")
expect "eraser's link is opened by another user (200)" "$(call "$h_else" getSharedThread token="$token1")" 200
server1=$(add_server "$h_eraser" "Eraser's search" "$secret1")
if [ -n "$server1" ]; then ok "eraser adds an MCP server with a bearer token ($server1)"; else bad "eraser's server was not added: $(head -c 300 "$tmp/body")"; fi
slow1=$(uuid)
run_input "$slow1" '[mock:slow] Refactor the parser, and take your time.' >"$tmp/slow.json"
(post_run "$h_eraser" chat "$tmp/slow.json" "$tmp/slow.frames" >"$tmp/slow.code") &
slow_pid=$!
if wait_state "$h_eraser" "$slow1" working; then ok "eraser has a thread that works"; else bad "eraser's slow thread never worked (it is '$(state_of "$h_eraser" "$slow1")')"; fi

files2=$(make_files_thread "$h_eraser2")
expect "eraser-2's coder thread has three files in the volume" "$(files_in "$files2")" 3
expect "eraser-2 shares it (200)" "$(call "$h_eraser2" shareThread threadId="$files2" body:='{"visibility":"internal"}')" 200
token2=$(jq -r '.url // empty | sub("^.*/s/"; "")' "$tmp/body")
server2=$(add_server "$h_eraser2" "Eraser Two's search" "$secret2")
if [ -n "$server2" ]; then ok "eraser-2 adds a server of its own ($server2)"; else bad "eraser-2's server was not added"; fi
else1=$(make_chat_thread "$h_else" 'hello from somebody who is not erased')
expect "someone-else has a chat thread" "$(state_of "$h_else" "$else1")" "done"

rows_eraser_before=$(rows "$eraser")
rows_eraser2_before=$(rows "$eraser2")
expect "the database holds eraser's three threads and one server" "$(echo "$rows_eraser_before" | cut -d ' ' -f 1-2)" "3 1"
expect "and eraser-2's one thread and one server" "$(echo "$rows_eraser2_before" | cut -d ' ' -f 1-2)" "1 1"
expect "the sealed store grew by the two credentials" "$(($(sealed) - sealed_before))" 2
events_before=$(events_of "$files1" "$chat1" "$slow1")
if [ "$events_before" != unreadable ] && [ "$events_before" -gt 0 ]; then ok "the log of eraser's threads has $events_before events"; else bad "the log of eraser's threads cannot be read ($events_before)"; fi

# --- REFUSED, and nothing touched ---------------------------------------------------------------------------------------------
echo "== refused: no permission, not yours, a wrong confirmation, a job that works"
expect "someone-else (no account.delete) naming eraser's account is 403" "$(call "$h_else" deleteAccount account="$eraser" confirm="$eraser")" 403
expect "  with the code forbidden" "$(rpc_error_code "$tmp/body")" forbidden
expect "the administrator (no account.delete) is 403 too" "$(call "$h_admin" deleteAccount account="$eraser" confirm="$eraser")" 403
expect "eraser-2 naming eraser's account is 404 (not yours)" "$(call "$h_eraser2" deleteAccount account="$eraser" confirm="$eraser")" 404
cp "$tmp/body" "$tmp/not-yours.json"
expect "a key that does not exist is a 404 too" "$(call "$h_eraser2" deleteAccount account="nobody-$stamp@example.com" confirm="nobody-$stamp@example.com")" 404
expect "  and the same answer, body for body" "$(cmp -s "$tmp/body" "$tmp/not-yours.json" && echo same || echo different)" same
expect "eraser-2 with eraser's key as the confirmation of its own account is 400" "$(call "$h_eraser2" deleteAccount account="$eraser2" confirm="$eraser")" 400
expect "  with the code confirmation_mismatch" "$(rpc_error_code "$tmp/body")" confirmation_mismatch
expect "eraser with a confirmation that is not the key is 400" "$(call "$h_eraser" deleteAccount account="$eraser" confirm="not-the-key")" 400
expect "  with the code confirmation_mismatch" "$(rpc_error_code "$tmp/body")" confirmation_mismatch
expect "eraser with a thread that works is 409" "$(call "$h_eraser" deleteAccount account="$eraser" confirm="$eraser")" 409
expect "  with the code account_busy" "$(rpc_error_code "$tmp/body")" account_busy
case $(rpc_error_message "$tmp/body") in *"1 of your threads"*) ok "  and says how many threads work" ;; *) bad "  the message does not say that one thread works: $(rpc_error_message "$tmp/body")" ;; esac
expect "nothing was touched: the same rows" "$(rows "$eraser")" "$rows_eraser_before"
expect "  the thread still works" "$(state_of "$h_eraser" "$slow1")" working
expect "  the files are in the volume" "$(files_in "$files1")" 3
expect "  the link still opens" "$(call "$h_else" getSharedThread token="$token1")" 200

echo "== a thread that has been stopped is no obstacle"
expect "stopping the thread is accepted (200)" "$(call "$h_eraser" cancelThread threadId="$slow1")" 200
if wait_state "$h_eraser" "$slow1" cancelled; then ok "the thread is cancelled when the agent reports the stop"; else bad "the thread did not reach cancelled (it is '$(state_of "$h_eraser" "$slow1")')"; fi
wait "$slow_pid" 2>/dev/null || true

# --- ERASED -------------------------------------------------------------------------------------------------------------------
echo "== eraser deletes their account"
erased_before=$(metric accounts_erased_total)
expect "deleteAccount is 200" "$(call "$h_eraser" deleteAccount account="$eraser" confirm="$eraser")" 200
cp "$tmp/body" "$tmp/erased.json"
expect "it says the account is being erased" "$(jq -r '.status' "$tmp/erased.json")" erasing
expect "it counts the three threads" "$(jq -r '.threadsErased' "$tmp/erased.json")" 3
expect "it names what no call can erase, in the four closed words" \
  "$(jq -r '.notErased | sort | join(",")' "$tmp/erased.json")" "agent_store,backups,identity_provider,model_provider"
expect "it repeats the operator's note about the identity provider" "$(jq -r '.identityNote // empty' "$tmp/erased.json")" "$note_text"
case $(jq -r '.keptUntil // "none"' "$tmp/erased.json") in
  none | 20[0-9][0-9]-*) ok "keptUntil is absent (no counts of usage) or a date" ;;
  *) bad "keptUntil is neither absent nor a date: $(jq -r '.keptUntil' "$tmp/erased.json")" ;;
esac
for t in "$files1" "$chat1" "$slow1"; do
  expect "the thread $t is a 404" "$(call "$h_eraser" getThread threadId="$t")" 404
done
expect "the export of the coder thread is a 404" "$(rpc_file /dev/null -H "$h_eraser" exportThread threadId="$files1")" 404
expect "the link is a 404 for the user it was shown to" "$(call "$h_else" getSharedThread token="$token1")" 404
expect "and for eraser" "$(call "$h_eraser" getSharedThread token="$token1")" 404
expect "eraser's list of threads is empty" "$(rpc -H "$h_eraser" listThreads limit:=100 | jq -r 'length')" 0
expect "eraser's list of MCP servers is empty" "$(call "$h_eraser" listUserToolServers)" 200
expect "  none" "$(jq -r '.servers | length' "$tmp/body")" 0
expect "eraser's server is a 404 by its id" "$(call "$h_eraser" deleteUserToolServer serverId="$server1")" 404

# The files are erased by the purge sweep, which the answer does not wait for: poll.
n=0
while [ "$(files_in "$files1")$(volume_ls "threads/$chat1" | wc -l | tr -d ' ')$(volume_ls "threads/$slow1" | wc -l | tr -d ' ')" != "000" ] && [ "$n" -lt "$timeout" ]; do
  n=$((n + 1))
  sleep 1
done
expect "the directories of eraser's threads are gone from the volume" "$(files_in "$files1")" 0
expect "  the chat's too" "$(volume_ls "threads/$chat1" | wc -l | tr -d ' ')" 0
expect "  and the one that worked" "$(volume_ls "threads/$slow1" | wc -l | tr -d ' ')" 0
expect "nothing is left to purge (thread_purges_pending)" "$(metric thread_purges_pending)" 0
expect "the database holds no row of eraser (threads, servers, prompts, presets, devices, links, usage)" "$(rows "$eraser")" "0 0 0 0 0 0 0"
expect "  no event of their threads" "$(events_of "$files1" "$chat1" "$slow1")" 0
expect "  and the sealed credential is gone with the server" "$(sealed)" "$((sealed_before + 1))"
erased_after=$(metric accounts_erased_total)
if [ "$erased_before" != none ] && [ "$erased_after" != none ] && [ "$erased_after" -ge $((erased_before + 1)) ]; then
  ok "accounts_erased_total went up ($erased_before to $erased_after)"
else
  bad "accounts_erased_total did not go up (was '$erased_before', is '$erased_after')"
fi
expect "a second deleteAccount, with nothing left, is a 404" "$(call "$h_eraser" deleteAccount account="$eraser" confirm="$eraser")" 404

# --- THE OTHER PERSON ----------------------------------------------------------------------------------------------------------
echo "== the other people are as they were"
expect "eraser-2 naming the erased account is a 404" "$(call "$h_eraser2" deleteAccount account="$eraser" confirm="$eraser")" 404
expect "eraser-2's thread still reads" "$(call "$h_eraser2" getThread threadId="$files2")" 200
expect "  its link still opens" "$(call "$h_else" getSharedThread token="$token2")" 200
expect "  its three files are still in the volume" "$(files_in "$files2")" 3
expect "  its server is still listed" "$(call "$h_eraser2" listUserToolServers)" 200
expect "    one, with its credential" "$(jq -r '[.servers[] | select(.id == $id and .hasCredential == true)] | length' --arg id "$server2" "$tmp/body")" 1
expect "  its rows are still in the database" "$(rows "$eraser2")" "$rows_eraser2_before"
expect "  and its sealed credential" "$(sealed)" "$((sealed_before + 1))"
expect "someone-else's thread is untouched" "$(state_of "$h_else" "$else1")" "done"

# --- NO SECRET ------------------------------------------------------------------------------------------------------------------
echo "== no secret is in an answer or in the log"
found=0
for secret in "$secret1" "$secret2"; do
  if grep -qF "$secret" "$tmp/seen"; then found=1; fi
done
expect "no answer of this script held a token" "$found" 0
logs=$(compose logs --no-color "$service" 2>&1 || true)
found=0
for secret in "$secret1" "$secret2"; do
  case $logs in *"$secret"*) found=1 ;; esac
done
expect "the orchestrator's log has none either" "$found" 0
if [ -n "$logs" ]; then ok "  (the log was read: it has $(printf '%s\n' "$logs" | wc -l | tr -d ' ') lines)"; else bad "  the log is empty, so the check above read nothing"; fi

# --- clean up: eraser-2's account is erased by the same procedure ---------------------------------------------------------------
expect "eraser-2 deletes their own account too (200)" "$(call "$h_eraser2" deleteAccount account="$eraser2" confirm="$eraser2")" 200
expect "  and its thread is a 404" "$(call "$h_eraser2" getThread threadId="$files2")" 404
expect "  and its link" "$(call "$h_else" getSharedThread token="$token2")" 404
expect "someone-else's thread is still there" "$(state_of "$h_else" "$else1")" "done"
call "$h_else" deleteThread threadId="$else1" >/dev/null || true

finish
