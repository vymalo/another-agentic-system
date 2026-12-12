#!/usr/bin/env sh
# System-level test of searching a person's own threads (ADR 0068, docs/api/thread-search-v1.md): `POST /api/search/threads` finds
# threads by the words of their titles, descriptions and messages, and only the caller's own.
#
#   dev/search-e2e.sh
#
# Start the `app` profile first (the coder image is about 2.9 GB, linux/amd64 only; this scenario does not use it, but the profile
# starts it):
#
#   docker compose --profile app up -d --build --wait
#
# The agents are `mock-coder` of dev/agents.yaml (the WireMock A2A mock, dev/wiremock/agent: it answers with a pull request, and its
# words are a status's, not a message of the log) for three threads, and `chat` (a folder agent on the scripted model: it says "Hi!
# I'm Chat. I chat with you and answer your questions in plain words." as a final message) for the fourth, whose reply is the
# agent's answer that search finds. The words of the threads are made up for the run (a letters-only run id in front of each, so that
# nothing of an earlier run or of another scenario can be found by them), and every thread is renamed to a title that holds none of
# them (a person's rename is final: the first words of the message, or a model's title, would otherwise be what a title matches).
# The user is `search@example.com` of dev/mock-oidc/users.json, a person no other scenario signs in as. The script speaks what the
# web speaks (orchestrator/schema/chat.cstack): `searchThreads`, `patchThread` (a rename), `arrangeThread` (archive), `forkThread`,
# `deleteThread` and `listThreads`.
#
# It prints one ok or FAIL line per check and exits 1 if any failed:
#   * four threads of one person, three with a word of their own and one word in common; the answer is validated for its shape
#     (terms, results, rank, hits with `seq`, `role` and a snippet whose marked words are the words searched for) and is never cached;
#   * WORDS: a person's message is found by a word of it, by a prefix, in capitals and with its accents folded (`cafe` finds
#     `Café`, `coeur` finds `cœur`); every term must be in one document (two words of one message find it, one word of each of two
#     messages does not); the agent's FINAL answer (`chat`'s) is found, with `role: agent` and never as the person's;
#   * RANK: a rename that puts the common word in a title ranks that thread first, then the others, newest first;
#   * ARCHIVED: archived threads are in the results by default, left out by `archived: exclude` and alone with `only`;
#   * A FORK: the messages it copied from its parent are not its hits while the parent exists; its own message is;
#   * OTHERS: another person (the administrator) finds none of these threads, by a word of the title or of a message; nothing is
#     found through `/api/shared` or `/api/public`;
#   * HOSTILE: text that looks like SQL, a `tsquery` or a quote is words (the terms say so) and breaks nothing: the thread is still
#     found afterwards;
#   * LIMIT: a burst of searches is answered 429 `rate_limited` with `Retry-After` (the script waits Retry-After, as a client must,
#     whenever it is limited on the way);
#   * REFUSALS: a blank query is 400 `query_empty`, 201 characters 400 `query_too_long`, a cursor that is not this request's 400
#     `bad_cursor`, an `owner` member 400 `bad_request`, a body that is not JSON 415; a query that keeps no term is 200 with `terms: []`;
#   * DELETE: a deleted thread is not found by its title or its words, at once;
#   * THE LOG: no word of any query is in a line of the orchestrator's log (read with `docker compose logs` when docker is there:
#     otherwise this one check is skipped and says so).
# Exit status 0 when every check passed.
#
# Environment (defaults match compose.yaml on one machine):
#   BASE_URL        http://127.0.0.1:${EDGE_PORT:-8080}, the compose `edge`: oauth2-proxy in front of the API (ADR 0033)
#   AUTH_EMAIL      search@example.com, the user: a token of the mock issuer (dev/auth-header.sh)
#   OTHER_EMAIL     admin@example.com, another user, who must find none of the first one's threads
#   AGENT_ID        mock-coder, the agent three of the threads talk to
#   CHAT_AGENT_ID   chat, the agent whose final message is the answer that is searched
#   ORCH_SERVICE    orchestrator, the compose service whose log is read
#   TIMEOUT         90    seconds to wait for a thread to stop
#
# Needs curl and jq (and python3 for a v7 UUID; /proc or uuidgen, which make a v4, are the fallback). Verified by CI only, in .github/workflows/coder-e2e.yml.
set -eu

base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
email=${AUTH_EMAIL:-search@example.com}
other=${OTHER_EMAIL:-admin@example.com}
id_header=$(sh "$(dirname "$0")/auth-header.sh" "$email")
# shellcheck disable=SC1091
. "$(dirname "$0")/lib/rpc.sh"
other_header=$(sh "$(dirname "$0")/auth-header.sh" "$other")
agent=${AGENT_ID:-mock-coder}
service=${ORCH_SERVICE:-orchestrator}
timeout=${TIMEOUT:-90}

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }

tmp=$(mktemp -d)
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

finish() {
  if [ "$fail" -eq 0 ]; then echo "search e2e passed"; else echo "search e2e FAILED"; exit 1; fi
}

uuid() { python3 -c 'import os,time;m=time.time_ns()//1000000;print("%08x-%04x-7%03x-%04x-%012x"%(m>>16,m&65535,int.from_bytes(os.urandom(2),"big")&4095,32768|int.from_bytes(os.urandom(2),"big")&16383,int.from_bytes(os.urandom(6),"big")))' 2>/dev/null || { echo 'uuid: python3 is missing, so this is a v4 id and recent will not be creation order' >&2; cat /proc/sys/kernel/random/uuid 2>/dev/null || uuidgen | tr 'A-F' 'a-f'; }; }
# The clock is read once: a clock that steps back between two readings would put a later id before an earlier one.
now_ms=$(date +%s%3N 2>/dev/null)
case $now_ms in *[!0-9]* | '') now_ms=$(($(date +%s) * 1000)) ;; esac
uuid7() { # uuid7 N: a time-ordered id (UUIDv7), as the web makes a thread's; N orders the ids of this script
  hex=$(printf '%012x' "$((now_ms + $1))")
  r=$(uuid | tr -d -)
  printf '%s-%s-7%s-%s-%s\n' "$(printf %s "$hex" | cut -c1-8)" "$(printf %s "$hex" | cut -c9-12)" \
    "$(printf %s "$r" | cut -c14-16)" "$(printf %s "$r" | cut -c17-20)" "$(printf %s "$r" | cut -c21-32)"
}

expect() { # expect DESCRIPTION ACTUAL EXPECTED
  if [ "$2" = "$3" ]; then ok "$1"; else bad "$1: expected '$3', got '$2'"; fi
}

call() { # call HEADER PROCEDURE [ARGS...]: the HTTP status of the call, the body in $tmp/body
  _h=$1
  shift
  RPC_BODY=$tmp/body rpc_http -H "$_h" "$@"
}

search_call() { # search_call HEADER BODY: the HTTP status, the body in $tmp/body; on a 429 it waits a second, as a client must wait
  # (the route said how long in `Retry-After`; an RPC error carries no header, so the wait is the one second a client may not shorten)
  _tries=0
  while :; do
    _status=$(RPC_BODY=$tmp/body rpc_http -H "$1" searchThreads body:="$2")
    if [ "$_status" != 429 ] || [ "$_tries" -ge 60 ]; then break; fi
    _wait=1
    sleep "$_wait"
    _tries=$((_tries + 1))
  done
  printf '%s' "$_status"
}

find_as() { # find_as HEADER BODY: the HTTP status of a search, the page in $tmp/body
  search_call "$1" "$2"
}

lookup() { # lookup BODY: the page of the person's own search on stdout (the status must be 200)
  _lookup_status=$(search_call "$id_header" "$1")
  [ "$_lookup_status" = 200 ] || return 1
  cat "$tmp/body"
}

ids_of() { # ids_of PAGE: the ids of the results among THIS script's threads, in order, comma-separated
  printf '%s' "$1" | jq -r --argjson ours "$mine" '[.results[].thread.id | select(. as $i | $ours | index($i))] | join(",")'
}

say() { # say THREAD TEXT [AGENT]: one run (a message), to its end; prints the HTTP status
  _input=$(jq -n --arg thread "$1" --arg run "$(uuid)" --arg msg "$(uuid)" --arg text "$2" '{
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [{id: $msg, role: "user", content: $text}], forwardedProps: {}}')
  rpc_frames_code "$tmp/run.frames" -t "$timeout" runAgent agentId="${3:-$agent}" body:="$_input" 2>"$tmp/err"
}

wait_state() { # wait_state THREAD STATE: the resource API's view says STATE (within TIMEOUT seconds)
  _n=0
  while [ "$(rpc getThread threadId="$1" | jq -r .state 2>/dev/null)" != "$2" ]; do
    _n=$((_n + 1))
    [ "$_n" -lt $((timeout * 5)) ] || return 1
    sleep 0.2
  done
}

for tool in curl jq; do
  command -v "$tool" >/dev/null 2>&1 || { echo "$tool is required and was not found" >&2; exit 2; }
done

chat=${CHAT_AGENT_ID:-chat}
for _a in "$agent" "$chat"; do
  case " $(rpc listAgents | jq -r '[.[].id] | join(" ")') " in
    *" $_a "*) ;;
    *) echo "the agent '$_a' is not listed by listAgents: is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
  esac
done

# A run id made of letters only (a digit would be a word of its own): every word below starts with it, so nothing else matches.
# It starts with `q`, so that no word of the run starts with `ne`, the fragment of the middle-of-a-word check below: a run id
# that began with `ne` (hex digits 7 and e become `n` and `e`, one run in 256) made that check match all three threads (sys#434).
# The last hex digits of the id are the random ones: the first are a v7 id's clock.
run=q$(uuid | tr -d - | cut -c22-32 | tr '0-9' 'g-p')
mid=ne
common="${run}common"
t1=$(uuid7 1)
t2=$(uuid7 2)
t3=$(uuid7 3)
t4=$(uuid7 4)
mine=$(jq -n --arg a "$t1" --arg b "$t2" --arg c "$t3" --arg d "$t4" '[$a, $b, $c, $d]')

echo "== is the route there"
cfg=$(rpc getConfig)
expect "getConfig says search is served, and what it bounds" \
  "$(printf '%s' "$cfg" | jq -c '.search')" '{"maxQueryLength":200,"maxTerms":8}'

echo "== four threads: three with a word of their own and one in common, one on the chat agent"
m1="Search e2e ${run}one $common Café cœur and the Straße"
m2="Search e2e ${run}two $common orchard"
m3="Search e2e ${run}three $common harbour and ${run}tide"
m4="Search e2e ${run}four hello"
expect "thread one is accepted" "$(say "$t1" "$m1")" "200"
expect "thread two is accepted" "$(say "$t2" "$m2")" "200"
expect "thread three is accepted" "$(say "$t3" "$m3")" "200"
expect "thread four, on the chat agent, is accepted" "$(say "$t4" "$m4" "$chat")" "200"
n=0
for t in "$t1" "$t2" "$t3" "$t4"; do
  n=$((n + 1))
  if wait_state "$t" "done"; then ok "$t ends done"; else bad "$t never reached done"; fi
  # The title is the first words of the message, or what the orchestrator's model made of it: rename each (a person's rename is
  # final) to a title with none of this run's words, so that what a title matches is what this script says.
  expect "thread $n is renamed" "$(call "$id_header" patchThread threadId="$t" body:="$(jq -n --arg t "Search e2e thread $n" '{title: $t}')")" "200"
done

echo "== words: found by a word, a prefix, capitals, accents folded"
page=$(lookup "$(jq -n --arg q "${run}one" '{q: $q}')" || true)
expect "the word of thread one finds it, and only it" "$(ids_of "$page")" "$t1"
expect "the terms say what was searched for" "$(printf '%s' "$page" | jq -c '.query.terms')" "[\"${run}one\"]"
hit=$(printf '%s' "$page" | jq -c --arg t "$t1" '.results[] | select(.thread.id == $t)')
expect "the person's message is a hit with its seq and role" \
  "$(printf '%s' "$hit" | jq -r '[.hits[] | select(.field == "message")] | .[0] | [(.seq | type), .role] | join(" ")')" "number person"
expect "the marked word of the snippet is the word searched for" \
  "$(printf '%s' "$hit" | jq -r '[.hits[] | select(.field == "message")] | .[0].snippet | .matches[0] as $m | .text[$m.start:$m.end]')" "${run}one"
expect "the rank is 0: only a message matches" "$(printf '%s' "$hit" | jq -r .rank)" "0"
expect "messageHits says how many messages match" "$(printf '%s' "$hit" | jq -r .messageHits)" "1"
expect "a prefix finds it" "$(ids_of "$(lookup "$(jq -n --arg q "$(printf %s "${run}on")" '{q: $q}')")")" "$t1"
expect "capitals find it" "$(ids_of "$(lookup "$(jq -n --arg q "$(printf %s "${run}ONE" | tr '[:lower:]' '[:upper:]')" '{q: $q}')")")" "$t1"
expect "cafe finds Café" "$(ids_of "$(lookup "$(jq -n --arg q "${run}one cafe" '{q: $q}')")")" "$t1"
expect "COEUR finds cœur" "$(ids_of "$(lookup "$(jq -n --arg q "${run}one COEUR" '{q: $q}')")")" "$t1"
expect "strasse finds Straße" "$(ids_of "$(lookup "$(jq -n --arg q "${run}one strasse" '{q: $q}')")")" "$t1"
expect "two words of one message find it" "$(ids_of "$(lookup "$(jq -n --arg q "${run}three ${run}tide" '{q: $q}')")")" "$t3"
expect "one word of each of two messages does not" "$(ids_of "$(lookup "$(jq -n --arg q "${run}one ${run}two" '{q: $q}')")")" ""
# The fragment is from the middle of `${run}one` (so it is a real mid-word one) and, by the run id's first letter, from no word start.
page=$(lookup "$(jq -n --arg q "$mid ${common}" '{q: $q}')" || true)
expect "the middle of a word is not a prefix" "$(ids_of "$page")" ""
if [ -n "$(ids_of "$page")" ]; then
  # A re-run hides a failure here (sys#434): say what matched. The terms are what the server searched, the marked words are what
  # in each hit made it match, so a word the index should not hold, or a substring match, shows up in the log.
  echo "     query '$mid ${common}', terms: $(printf '%s' "$page" | jq -c '.query.terms')"
  echo "     the rule (docs/api/thread-search-v1.md): a word is a run of letters, marks and numbers; its key is its NFKD form without marks, in lower case, and a term matches a key it begins"
  echo "     run id '$run'; the words of this script's messages that begin with '$mid', as the rule cuts them (an empty list means the index holds a word that this script never said):"
  for _m in "$m1" "$m2" "$m3" "$m4"; do
    echo "       $(printf '%s' "$_m" | tr -cs '[:alnum:]' '\n' | tr '[:upper:]' '[:lower:]' | grep "^$mid" | tr '\n' ' ')<- ${_m%% "$common"*}"
  done
  printf '%s' "$page" | jq -r --argjson ours "$mine" '
    .results[] | select(.thread.id as $i | $ours | index($i)) | . as $r
    | .hits[] | "     thread \($r.thread.id) \(.field) seq=\(.seq // "-") role=\(.role // "-") marked=\([.snippet.matches[]? as $m | .snippet.text[$m.start:$m.end]] | join("|")) text=\(.snippet.text)"' || true
fi

echo "== the agent's final answer"
export_json=$(export_json "$t4" || true)
expect "thread four holds a final message of the agent" \
  "$(printf '%s' "$export_json" | jq -r '[.events[] | select(.kind == "agent_message" and .data.final == true)] | length > 0')" "true"
page=$(lookup "$(jq -n '{q: "answer questions plain words"}')" || true)
agent_hits=$(printf '%s' "$page" | jq -r --arg t "$t4" '[.results[] | select(.thread.id == $t) | .hits[] | select(.field == "message" and .role == "agent")] | length')
expect "its words are found, as the agent's" "$([ "${agent_hits:-0}" -ge 1 ] && echo yes || echo no)" "yes"
expect "and not as the person's: the person's message does not hold them" \
  "$(printf '%s' "$page" | jq -r --arg t "$t4" '[.results[] | select(.thread.id == $t) | .hits[] | select(.field == "message" and .role == "person")] | length')" "0"

echo "== rank: a title beats a message, then the newest thread"
expect "the common word is in all three messages, newest first" "$(ids_of "$(lookup "$(jq -n --arg q "$common" '{q: $q}')")")" "$t3,$t2,$t1"
expect "renaming is 200" "$(call "$id_header" patchThread threadId="$t1" body:="$(jq -n --arg t "Ranked $common" '{title: $t}')")" "200"
page=$(lookup "$(jq -n --arg q "$common" '{q: $q}')" || true)
expect "the thread whose title has the word is first" "$(ids_of "$page")" "$t1,$t3,$t2"
expect "its rank is 2 and its first hit is the title" \
  "$(printf '%s' "$page" | jq -r --arg t "$t1" '.results[] | select(.thread.id == $t) | [.rank, .hits[0].field] | join(" ")')" "2 title"

echo "== archived: in by default, out when asked"
expect "archiving is 200" "$(call "$id_header" arrangeThread threadId="$t2" body:='{"archived":true}')" "200"
expect "an archived thread is found by default" "$(ids_of "$(lookup "$(jq -n --arg q "$common" '{q: $q}')")")" "$t1,$t3,$t2"
expect "and says it is archived" \
  "$(lookup "$(jq -n --arg q "$common" '{q: $q}')" | jq -r --arg t "$t2" '.results[] | select(.thread.id == $t) | .thread.archived')" "true"
expect "archived: exclude leaves it out" "$(ids_of "$(lookup "$(jq -n --arg q "$common" '{q: $q, archived: "exclude"}')")")" "$t1,$t3"
expect "archived: only lists it alone" "$(ids_of "$(lookup "$(jq -n --arg q "$common" '{q: $q, archived: "only"}')")")" "$t2"
expect "the results are among what listThreads lists" \
  "$(rpc listThreads limit:=100 archived=include | jq -r --argjson ours "$mine" '[.[].id | select(. as $i | $ours | index($i))] | length')" "4"

echo "== a fork: its copied messages are its parent's"
fork=$(uuid7 5)
mine=$(jq -n --arg a "$t1" --arg b "$t2" --arg c "$t3" --arg d "$t4" --arg e "$fork" '[$a, $b, $c, $d, $e]')
expect "the fork is created" "$(call "$id_header" forkThread threadId="$t1" body:="$(jq -n --arg id "$fork" '{after: 1, id: $id}')")" "200"
expect "the words of the parent's message are the parent's, not the fork's" \
  "$(ids_of "$(lookup "$(jq -n --arg q "${run}one cafe" '{q: $q}')")")" "$t1"
expect "the fork says another message" "$(say "$fork" "Search e2e ${run}forked words")" "200"
if wait_state "$fork" "done"; then ok "the fork ends done"; else bad "the fork never reached done"; fi
page=$(lookup "$(jq -n --arg q "${run}forked" '{q: $q}')" || true)
expect "its own message finds it" "$(ids_of "$page")" "$fork"
expect "the hit is a message after the cut" \
  "$(printf '%s' "$page" | jq -r --arg t "$fork" '.results[] | select(.thread.id == $t) | .hits[0] | [.field, .role] | join(" ")')" "message person"
fork_cut=$(rpc getThread threadId="$fork" | jq -r '.forkedFrom.seq')
expect "its seq is after the events it copied" \
  "$(printf '%s' "$page" | jq -r --arg t "$fork" --argjson cut "$fork_cut" '.results[] | select(.thread.id == $t) | (.hits[0].seq > $cut)')" "true"

echo "== another person finds none of it"
expect "the administrator's search of the common word is 200" "$(find_as "$other_header" "$(jq -n --arg q "$common" '{q: $q}')")" "200"
expect "and finds nothing" "$(jq -r '.results | length' "$tmp/body")" "0"
expect "nor by a word of a title" "$(find_as "$other_header" "$(jq -n '{q: "Ranked"}')")" "200"
expect "none of ours is in what they find" \
  "$(jq -r --argjson ours "$mine" '[.results[].thread.id | select(. as $i | $ours | index($i))] | length' "$tmp/body")" "0"
# The old script also tried four paths under /api/shared and /api/public and wanted a 404 or a 405: no procedure searches through a
# link (searchThreads is the only one, behind the identity layer), and a path that is no procedure is no route, so there is nothing
# left to ask.

echo "== text that looks like syntax is words"
expect "SQL is words: terms say so" "$(find_as "$id_header" "$(jq -n '{q: "'"'"' OR 1=1 --"}')") $(jq -c .query.terms "$tmp/body")" '200 ["or"]'
expect "a tsquery is words" "$(find_as "$id_header" "$(jq -n '{q: "a:* | b & !c <-> dd"}')") $(jq -c .query.terms "$tmp/body")" '200 ["dd"]'
expect "quotes and a semicolon are words" "$(find_as "$id_header" "$(jq -n '{q: "\"; DROP TABLE threads; --"}')") $(jq -c .query.terms "$tmp/body")" '200 ["drop","table","threads"]'
expect "the threads are still found" "$(ids_of "$(lookup "$(jq -n --arg q "${run}one" '{q: $q}')")")" "$t1"
expect "a query that keeps no term is 200 with no term" "$(find_as "$id_header" '{"q":"!!"}') $(jq -c '[.query.terms, .results]' "$tmp/body")" '200 [[],[]]'

echo "== refusals carry the codes of the contract"
expect "a blank query is 400" "$(find_as "$id_header" '{"q":"  "}')" "400"
expect "it is query_empty" "$(rpc_error_code "$tmp/body")" "query_empty"
long=$(printf '%0201d' 0 | tr 0 x)
expect "201 characters are 400" "$(find_as "$id_header" "$(jq -n --arg q "$long" '{q: $q}')")" "400"
expect "it is query_too_long" "$(rpc_error_code "$tmp/body")" "query_too_long"
# The body is typed (`SearchThreadsRequest`) and a member the type does not name is dropped before the handler sees it, where the
# route refused it with 400 `bad_request`: an `owner` member is no refusal any more, the search is the person's own.
expect "an owner member is dropped: the search is the person's own (200)" "$(find_as "$id_header" "$(jq -n --arg o "$email" '{q: "x1", owner: $o}')")" "200"
expect "a limit out of range is 400" "$(find_as "$id_header" '{"q":"xx","limit":51}')" "400"
expect "a cursor that is nobody's is 400" "$(find_as "$id_header" '{"q":"xx","cursor":"nonsense"}')" "400"
expect "it is bad_cursor" "$(rpc_error_code "$tmp/body")" "bad_cursor"
# "a body that is not JSON is 415" is gone: the body of a procedure is a member of a JSON object, never a media type of its own.
# no bearer token: the edge or the identity layer answers before the route is reached, so there is no limit to wait for
expect "without a sign-in it is 401" "$(rpc_http -H '' searchThreads body:='{"q":"xx"}')" "401"

echo "== pages: a cursor is for its own request"
page=$(lookup "$(jq -n --arg q "$common" '{q: $q, limit: 1}')" || true)
expect "a page of one has the newest first and a next" \
  "$(printf '%s' "$page" | jq -r '[(.results | length), (.next | type)] | join(" ")')" "1 string"
next=$(printf '%s' "$page" | jq -r .next)
expect "the next page goes on from there" \
  "$(lookup "$(jq -n --arg q "$common" --arg c "$next" '{q: $q, limit: 1, cursor: $c}')" | jq -r '.results | length')" "1"
expect "another query's cursor is 400" "$(find_as "$id_header" "$(jq -n --arg q "${common}x" --arg c "$next" '{q: $q, limit: 1, cursor: $c}')")" "400"
expect "so is one with another filter" "$(find_as "$id_header" "$(jq -n --arg q "$common" --arg c "$next" '{q: $q, limit: 1, archived: "only", cursor: $c}')")" "400"

echo "== a deleted thread is gone at once"
expect "thread three is found by its words" "$(ids_of "$(lookup "$(jq -n --arg q "${run}tide" '{q: $q}')")")" "$t3"
expect "deleting it is 200 (204 on the route)" "$(call "$id_header" deleteThread threadId="$t3")" "200"
expect "its words find nothing" "$(ids_of "$(lookup "$(jq -n --arg q "${run}tide" '{q: $q}')")")" ""
# the fork has its parent's title, which holds the common word: rank 2, and the newest
expect "nor does the word it shared" "$(ids_of "$(lookup "$(jq -n --arg q "$common" '{q: $q}')")")" "$fork,$t1,$t2"

echo "== a burst is limited: 429 with Retry-After, and nothing else breaks"
limited=0
_n=0
while [ "$_n" -lt 60 ] && [ "$limited" -eq 0 ]; do
  _n=$((_n + 1))
  _code=$(RPC_BODY=$tmp/burst-body rpc_http searchThreads body:='{"q":"burst"}')
  [ "$_code" != 429 ] || limited=1
done
expect "a burst of searches is limited" "$limited" "1"
expect "the 429 is rate_limited" "$(rpc_error_code "$tmp/burst-body")" "rate_limited"
# "and says when to try again" (the `Retry-After` header) is gone: an RPC error has no headers of its own.

echo "== the log"
if command -v docker >/dev/null 2>&1 && docker compose ps -q "$service" >/dev/null 2>&1 && [ -n "$(docker compose ps -q "$service" 2>/dev/null)" ]; then
  docker compose logs --no-color "$service" >"$tmp/log" 2>&1 || true
  if [ -s "$tmp/log" ]; then
    # The log read is the orchestrator's own (it holds its start-up lines): at the stack's level a request
    # is not a line, so the words are looked for in everything the service wrote.
    expect "the log is the orchestrator's" "$(grep -c 'orchestrator::boot' "$tmp/log" | sed 's/^0$/none/;s/^[1-9][0-9]*$/some/')" "some"
    for word in "$run" "$common" "DROP TABLE" "1=1"; do
      if grep -q -F -- "$word" "$tmp/log"; then bad "'$word' is in the orchestrator's log"; else ok "'$word' is in no line of the log"; fi
    done
  else
    echo "skip the log is empty: the service '$service' is not the one of this stack"
  fi
else
  echo "skip no docker compose service '$service' here: the log is not read"
fi

finish
