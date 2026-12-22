#!/usr/bin/env sh
# Exercises the mocks of the agents' own tools and models over plain HTTP, one call per behaviour, so they cannot
# rot unnoticed (cargo xtask check mocks does the WireMock stand-in agents):
#   * the mock web-search MCP server, `mock-mcp-search` (dev/mock-mcp-search, dev/README.md "Mock web search (MCP)");
#   * the scripted models of the agents that are only a folder, on the WireMock `mock-model` (dev/wiremock/model,
#     dev/README.md "Several agents"; `mock-title` (also `[mock:title-slow]`, answered after six seconds, for dev/delete-e2e.sh) and `mock-description`, the models of the orchestrator's own title and description tasks): `mock-persona` greets from the persona lines, `mock-researcher` calls
#     `search__web_search` and then names the first link of the results, and for a question that carries
#     `[mock:cards]` goes on to `ui_catalog` and `show` (a Text, three cards and a graph) before it answers. Since adam-rs
#     cf6ddbb the agents stream their model calls, so each of those scripts also has an SSE twin (`*-stream.json`, the same
#     matchers plus `"stream": true`, one priority above): the twins are played here too and must say what the plain script says.
#     `mock-persona` also has `[mock:slow]` (dev/steer-e2e.sh): a request whose last message carries it is answered at once with a call of `ui_catalog`, the request with
#     its result is answered after 20 s, plain and as a stream (the two probes run side by side, so the check takes about 20 s), and the next request of the conversation is answered at once.
#   * the `[mock:own-search]` script of `mock-persona` (dev/user-tools-relay-e2e.sh, ADR 0046): the chat calls the tool of a server a person added (the newest, last in the array), whose name has a
#     random id (`u-<ten characters>__web_search`) that the script reads from the functions it is offered (WireMock's response templating over the request body), answers
#     with the first link of the result, and says that no search server of the person's own is offered when none is (the deployment's `websearch__web_search` is not one);
#     each turn is played with its SSE twin.
#   * the `[mock:plan]` script of `mock-persona` (dev/agents-e2e.sh, ADR 0050): the chat starts its `planner` helper (a sub-agent of its folder) with `subagent_start` and `wait` (adam-rs ADR 0089 slice C4, 6ebddc2: no tool is named after a subagent), the helper's own run answers with a plan, and the chat shows it and waits for the person; each turn is played with its SSE twin.
#   * the `[mock:plan-session]` script of `mock-persona` (dev/agents-e2e.sh, adam-rs ADR 0045 slice 6): the chat starts its `planner` as a
#     session it keeps open (`subagent_start`, `keep_open: true`), the round's own run answers with a plan, the chat says it waits, then says
#     the plan is ready when adam hands it the round's report (a tool result whose text says `report: done`), and the person's second round to
#     the same session (`[mock:plan-session-r2]`) is answered as round two; each turn is played with its SSE twin.
#   * the `[mock:football]` script of `mock-persona` (dev/mentions-e2e.sh, dev/README.md "Mentions"): the chat's model asks `mock-researcher`, `mock-browser` and
#     `mock-coder` with the thread tool `ask_agent`, one call a turn, then names the three answers it finds in the results; each turn is played with its SSE twin.
#   * the `[mock:team-read]` and `[mock:team-summary]` scripts of `mock-team-lead` (dev/team-lead-e2e.sh, docs/guides/run-a-team-chat-locally.md): the lead of a team reads the steps
#     of its thread 30 times with `read_thread` and asks for the summary; each turn is played with its SSE twin.
#   * the `[mock:browse]` script of `mock-persona` and `mock-browse`, the browser agent's own model (dev/browser-e2e.sh, dev/README.md "The browser agent"): the chat asks
#     `browser` with `ask_agent` and names what the page says; the browser resets, opens the page, reads it, takes a screenshot on `[mock:shot]` and
#     answers with the page's words and URL and the screenshot it shared, as Markdown; with `[mock:browser-tool]` the chat starts its own sub-agent
#     `browser` instead, with `subagent_start` (dev/chat-browser-e2e.sh), and names the screenshot the browser kept (adam-rs ADR 0089 C4: a remote
#     subagent's files are not shared); each turn is played with its SSE twin.
#   * the `[mock:share]` script of the coder's model, `mock-coder` on `mock-openai` (dev/wiremock/coder-share, ours; the other scripts of
#     that mock are adam-rs's, vendored): the coder makes three files, shares them with `share_file` and places two of them in a
#     surface with `Image` (dev/artifact-e2e.sh). Each turn is played, with its SSE twin, and the files the script writes, the PNG it
#     decodes and the hashes the `Image`s name are compared with dev/wiremock/coder-share/files/, the one source of the bytes.
#   * the `[mock:tier]` script of the same model (dev/wiremock/coder-tier, ours; dev/tier-real-e2e.sh): the coder starts a scratch project, writes a file and answers, the
#     same whatever the access tier of the message (the coder refuses the write at `plan`, not the script); each turn is played with its SSE twin.
# CI runs it after `docker compose --profile app up -d --wait mock-mcp-search mock-model mock-openai`.
#
#   dev/check-agent-mocks.sh [SEARCH_URL [MODEL_URL [CODER_MODEL_URL]]]
#     SEARCH_URL       default: http://127.0.0.1:${MOCK_MCP_SEARCH_PORT:-8096}
#     MODEL_URL        default: http://127.0.0.1:${MOCK_MODEL_PORT:-8094}
#     CODER_MODEL_URL  default: http://127.0.0.1:${MOCK_OPENAI_PORT:-8091}; when it is not given and nothing answers there, the
#                      `[mock:share]` checks are skipped (a stack without mock-openai); given, they must pass
#
# It plays the MCP handshake as a client does (initialize, notifications/initialized, tools/list, tools/call),
# then the answers a client has to cope with (an empty result, a tool error, a refused token, 405 on GET), and
# it EMPTIES the server's journal of calls (DELETE /__journal) before and after, and the request journal of the
# model mocks (DELETE /__admin/requests, on both), so run it on a stack you are not in the middle of a scenario on.
# MOCK_MCP_TOKEN names the bearer token (default: the one of compose.yaml).
#
# Needs: curl, jq, and sha256sum, shasum or openssl (the journal of the mock search holds the SHA-256 of the token a call carried; macOS has shasum, not sha256sum).
# Exit status 0 when every check passes.
set -eu

SEARCH=${1:-http://127.0.0.1:${MOCK_MCP_SEARCH_PORT:-8096}}
MODEL=${2:-http://127.0.0.1:${MOCK_MODEL_PORT:-8094}}
CODER=${3:-http://127.0.0.1:${MOCK_OPENAI_PORT:-8091}}
SHARE_FILES=$(cd "$(dirname "$0")" && pwd)/wiremock/coder-share/files
TOKEN=${MOCK_MCP_TOKEN:-dev-search-token}
ICON_PREFIX='data:image/svg+xml;base64,'
# sha256_stdin: the SHA-256 of what is read, in hex, with whichever of the three tools the machine has (sha256sum is GNU's; macOS has shasum; openssl is nearly everywhere).
# Chosen here, at the top, so that a machine with none stops before the first check rather than in the middle of the run.
if command -v sha256sum >/dev/null 2>&1; then
  sha256_stdin() { sha256sum | cut -d ' ' -f 1; }
elif command -v shasum >/dev/null 2>&1; then
  sha256_stdin() { shasum -a 256 | cut -d ' ' -f 1; }
elif command -v openssl >/dev/null 2>&1; then
  sha256_stdin() { openssl dgst -sha256 -r | cut -d ' ' -f 1; }
else
  echo "sha256sum, shasum or openssl is required and none was found" >&2
  exit 2
fi
fail=0
TMPH=$(mktemp)
TMPB=$(mktemp)
TMPD=$(mktemp -d)
trap 'rm -rf "$TMPH" "$TMPB" "$TMPD"' EXIT

check() { # check DESCRIPTION ACTUAL EXPECTED
  if [ "$2" = "$3" ]; then
    echo "ok    $1"
  else
    echo "FAIL  $1: expected '$3', got '$2'" >&2
    fail=1
  fi
}

# mcp BODY [CURL_ARG...]: the raw answer to a POST of the JSON-RPC message BODY, with the token and the Accept
# header the transport spec demands; extra arguments (more headers, -D -, -w ...) come after.
mcp() {
  _body=$1
  shift
  curl -sS -X POST "$SEARCH/mcp" -H "Authorization: Bearer $TOKEN" -H 'content-type: application/json' \
    -H 'accept: application/json, text/event-stream' --data-binary "$_body" "$@"
}

# status BODY [CURL_ARG...]: only the HTTP status.
status() {
  _body=$1
  shift
  mcp "$_body" -o /dev/null -w '%{http_code}' "$@"
}

rpc() { # rpc ID METHOD [PARAMS_JSON]
  jq -cn --argjson id "$1" --arg m "$2" --argjson p "${3:-null}" \
    '{jsonrpc: "2.0", id: $id, method: $m} + (if $p == null then {} else {params: $p} end)'
}

search() { # search QUERY: the tools/call message
  rpc 7 tools/call "$(jq -cn --arg q "$1" '{name: "web_search", arguments: {query: $q}}')"
}

echo "== $SEARCH (the mock web-search MCP server)"
check "healthz" "$(curl -sS -o /dev/null -w '%{http_code}' "$SEARCH/healthz")" "200"
curl -sS -X DELETE "$SEARCH/__journal" -o /dev/null

init=$(rpc 1 initialize '{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"check-agent-mocks","version":"1"}}')
check "initialize: 200, JSON, no session header" \
  "$(mcp "$init" -D - -o /dev/null | tr -d '\r' | awk 'NR == 1 {s = $2} tolower($0) ~ /^content-type: application\/json/ {j = 1} tolower($0) ~ /^mcp-session-id:/ {h = 1} END {print s, (j ? "json" : "other"), (h ? "session" : "stateless")}')" \
  "200 json stateless"
check "initialize: the requested version, the tools capability, the server's name and icon" \
  "$(mcp "$init" | jq -r '.result | [.protocolVersion, (.capabilities | keys | join("+")), .serverInfo.name, (.serverInfo.icons[0].src | startswith("'"$ICON_PREFIX"'"))] | join(" ")')" \
  "2025-11-25 tools mock-mcp-search true"
check "initialize: another version is answered with the newest this server speaks" \
  "$(mcp "$(rpc 1 initialize '{"protocolVersion":"2026-07-28"}')" | jq -r .result.protocolVersion)" "2025-11-25"
check "notifications/initialized: 202 and no body" \
  "$(status '{"jsonrpc":"2.0","method":"notifications/initialized"}' -H 'mcp-protocol-version: 2025-11-25')" "202"

tools=$(mcp "$(rpc 2 tools/list)" -H 'mcp-protocol-version: 2025-11-25')
check "tools/list: one tool, web_search, with the required query" \
  "$(printf '%s' "$tools" | jq -r '[(.result.tools | length), .result.tools[0].name, (.result.tools[0].inputSchema.required | join(","))] | join(" ")')" \
  "1 web_search query"
check "tools/list: the tool has an icon, a data: URI of an SVG" \
  "$(printf '%s' "$tools" | jq -r '.result.tools[0].icons[0] | [(.src | startswith("'"$ICON_PREFIX"'")), .mimeType] | join(" ")')" \
  "true image/svg+xml"
check "tools/list: the icon decodes to an SVG" \
  "$(printf '%s' "$tools" | jq -r '.result.tools[0].icons[0].src | ltrimstr("'"$ICON_PREFIX"'")' | base64 -d | cut -c1-4)" "<svg"

answer=$(mcp "$(search 'anything at all')")
check "tools/call: one text content, not an error" \
  "$(printf '%s' "$answer" | jq -r '[(.result.content | length), .result.content[0].type, .result.isError] | join(" ")')" "1 text false"
check "tools/call: the default results, numbered, with their links" \
  "$(printf '%s' "$answer" | jq -r '.result.content[0].text | [startswith("1. "), contains("https://example.org/mock-search/1"), contains("https://example.org/mock-search/2")] | join(" ")')" \
  "true true true"
check "tools/call: a keyword picks its own results" \
  "$(mcp "$(search 'Who won the football World Cup in 2014?')" | jq -r '.result.content[0].text | contains("https://example.org/mock-search/world-cup-2014")')" "true"
check "tools/call: the keyword async gives three results, the sources of the [mock:cards] script" \
  "$(mcp "$(search 'async programming')" | jq -r '[.result.content[0].text | scan("https://example.org/mock-search/[a-z-]+")] | join(" ")')" \
  "https://example.org/mock-search/async-book https://example.org/mock-search/async-futures https://example.org/mock-search/async-tokio"
check "tools/call: [mock:empty] -> No results." \
  "$(mcp "$(search 'x [mock:empty]')" | jq -r '[.result.content[0].text, .result.isError] | join(" ")')" "No results. false"
check "tools/call: [mock:error] -> a tool execution error" \
  "$(mcp "$(search '[mock:error]')" | jq -r '.result.isError')" "true"
check "tools/call: no query -> a tool execution error, not a protocol error" \
  "$(mcp "$(rpc 7 tools/call '{"name":"web_search","arguments":{}}')" | jq -r '[.result.isError, (.error // "none")] | join(" ")')" "true none"
check "tools/call: an unknown tool -> -32602" \
  "$(mcp "$(rpc 7 tools/call '{"name":"nope","arguments":{}}')" | jq -r .error.code)" "-32602"
check "a method it has not got -> -32601 (so a client probing server/discover falls back)" \
  "$(mcp "$(rpc 8 server/discover)" | jq -r .error.code)" "-32601"
check "ping -> {}" "$(mcp "$(rpc 9 ping)" | jq -c .result)" "{}"

check "no token -> 401" \
  "$(curl -s -o /dev/null -w '%{http_code}' -X POST "$SEARCH/mcp" -H 'content-type: application/json' -H 'accept: application/json, text/event-stream' -d "$(rpc 1 ping)")" "401"
check "another token -> 401" \
  "$(curl -s -o /dev/null -w '%{http_code}' -X POST "$SEARCH/mcp" -H 'Authorization: Bearer not-the-token' -H 'content-type: application/json' -H 'accept: application/json, text/event-stream' -d "$(rpc 1 ping)")" "401"
check "GET /mcp -> 405 (no SSE stream)" \
  "$(curl -s -o /dev/null -w '%{http_code}' "$SEARCH/mcp" -H "Authorization: Bearer $TOKEN" -H 'accept: text/event-stream')" "405"
check "DELETE /mcp -> 405 (no sessions)" \
  "$(curl -s -o /dev/null -w '%{http_code}' -X DELETE "$SEARCH/mcp" -H "Authorization: Bearer $TOKEN")" "405"
check "Accept without text/event-stream -> 406" \
  "$(curl -s -o /dev/null -w '%{http_code}' -X POST "$SEARCH/mcp" -H "Authorization: Bearer $TOKEN" -H 'content-type: application/json' -H 'accept: application/json' -d "$(rpc 1 ping)")" "406"
check "an unsupported MCP-Protocol-Version -> 400" \
  "$(status "$(rpc 1 ping)" -H 'mcp-protocol-version: 1999-01-01')" "400"

journal=$(curl -fsS "$SEARCH/__journal")
check "journal: the calls of the tool, in order, with their arguments" \
  "$(printf '%s' "$journal" | jq -r '[.calls[] | "\(.tool):\(.arguments.query // "-")"] | join("|")')" \
  "web_search:anything at all|web_search:Who won the football World Cup in 2014?|web_search:async programming|web_search:x [mock:empty]|web_search:[mock:error]|web_search:-"
check "journal: every call has a time" \
  "$(printf '%s' "$journal" | jq -r '[.calls[] | (.at | test("^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:.]+Z$"))] | unique | join(",")')" "true"
check "journal: every call says it carried the required token (a call without it is a 401, journaled never)" \
  "$(printf '%s' "$journal" | jq -r '[.calls[] | .bearer] | unique | join(",")')" "true"
mcp "$(search 'with a header')" -H 'X-Search-Tenant: probe' -H 'user-agent: probe' -o /dev/null
check "journal: the X-* headers of a call are kept, lower-cased (dev/tools-e2e.sh reads the header a toolServers entry sends)" \
  "$(curl -fsS "$SEARCH/__journal" | jq -c '.calls[-1].headers')" '{"x-search-tenant":"probe"}'
# A person's own token (dev/user-tools-relay-e2e.sh): any token that starts with MOCK_MCP_TOKEN_PREFIX (compose.yaml: `user-token-`) is accepted too,
# and the journals say which token a call carried (its SHA-256, never the token) and the Host it named.
OWN_PREFIX=${MOCK_MCP_TOKEN_PREFIX:-user-token-}
OWN_TOKEN="${OWN_PREFIX}check-agent-mocks-$$"
sha256_of() { printf '%s' "$1" | sha256_stdin; }
curl -sS -X DELETE "$SEARCH/__journal" -o /dev/null
check "a token that starts with the prefix of a person's own is accepted" \
  "$(curl -s -o /dev/null -w '%{http_code}' -X POST "$SEARCH/mcp" -H "Authorization: Bearer $OWN_TOKEN" -H 'content-type: application/json' -H 'accept: application/json, text/event-stream' -d "$(search 'own token')")" "200"
check "the prefix alone is not a token" \
  "$(curl -s -o /dev/null -w '%{http_code}' -X POST "$SEARCH/mcp" -H "Authorization: Bearer $OWN_PREFIX" -H 'content-type: application/json' -H 'accept: application/json, text/event-stream' -d "$(rpc 1 ping)")" "401"
check "a token that merely contains the prefix is not a token" \
  "$(curl -s -o /dev/null -w '%{http_code}' -X POST "$SEARCH/mcp" -H "Authorization: Bearer x$OWN_TOKEN" -H 'content-type: application/json' -H 'accept: application/json, text/event-stream' -d "$(rpc 1 ping)")" "401"
mcp "$(search 'required token')" -o /dev/null
journal=$(curl -fsS "$SEARCH/__journal")
check "journal: a call says the SHA-256 of the token it carried (the person's own one, then the required one), never the token" \
  "$(printf '%s' "$journal" | jq -r '[.calls[].token_sha256] | join(" ")')" "$(sha256_of "$OWN_TOKEN") $(sha256_of "$TOKEN")"
check "journal: the token itself is in neither journal" \
  "$(printf '%s' "$journal" | grep -c -e "$OWN_TOKEN" -e "$TOKEN" || true)" "0"
check "journal: a call says the Host it named (the way a scenario tells two names of this server apart)" \
  "$(printf '%s' "$journal" | jq -r '[.calls[].host | length > 0] | unique | join(",")')" "true"
check "journal: every request that reached /mcp is listed, a refused one too, with the digest of the token it carried" \
  "$(printf '%s' "$journal" | jq -r '[.requests[] | "\(.method):\(.rpc // "-"):\(.token_sha256 == null)"] | join(" ")')" \
  "POST:tools/call:false POST:-:false POST:-:false POST:tools/call:false"
check "journal: DELETE empties it" \
  "$(curl -fsS -X DELETE "$SEARCH/__journal" -o /dev/null && curl -fsS "$SEARCH/__journal" | jq -c '[.calls, .requests]')" "[[],[]]"

# --- the scripted models of the agents that are only a folder (WireMock, dev/wiremock/model) ---------
echo "== $MODEL (the model mock: mock-persona, mock-researcher, mock-browse, mock-title, mock-description)"
check "model mock: health" "$(curl -sS -o /dev/null -w '%{http_code}' "$MODEL/__admin/health")" "200"
curl -sS -X DELETE "$MODEL/__admin/requests" -o /dev/null

# completion MODEL_NAME MESSAGES_JSON: the first choice of a chat completion, as JSON.
# A third argument is the `tools` of the request (the functions the agent offers the model).
completion() {
  jq -cn --arg m "$1" --argjson msgs "$2" --argjson tools "${3:-null}" '{model: $m, messages: $msgs} + (if $tools == null then {} else {tools: $tools} end)' |
    curl -sS -X POST "$MODEL/v1/chat/completions" -H 'content-type: application/json' --data-binary @- | jq -c '.choices[0]'
}
# The system prompt of an agent that follows the persona convention (the body opens with the two lines).
system() { jq -cn --arg n "$1" --arg s "$2" '{role: "system", content: ("Your name is \($n).\nIn one sentence: \($s).\n\nYou are \($n), a test persona.")}'; }
user() { jq -cn --arg t "$1" '{role: "user", content: $t}'; }
assistant() { jq -cn --arg t "$1" '{role: "assistant", content: $t}'; }
call() { # call ID TOOL: an assistant message that calls a tool
  jq -cn --arg id "$1" --arg tool "$2" '{role: "assistant", content: null, tool_calls: [{id: $id, type: "function", function: {name: $tool, arguments: "{}"}}]}'
}
result() { jq -cn --arg id "$1" --arg c "$2" '{role: "tool", tool_call_id: $id, content: $c}'; }

greeting=$(completion mock-persona "[$(system Chat 'I chat with you and answer your questions in plain words'), $(user hi)]")
check "mock-persona: a greeting built from the two persona lines" \
  "$(printf '%s' "$greeting" | jq -r '[.message.content, .finish_reason] | join(" | ")')" \
  "Hi! I'm Chat. I chat with you and answer your questions in plain words. | stop"
check "mock-persona: any folder that follows the convention (a fourth agent): its own name and summary" \
  "$(completion mock-persona "[$(system 'Dr Who-2' 'I help with the chores'), $(user 'what can you do?')]" | jq -r .message.content)" \
  "Hi! I'm Dr Who-2. I help with the chores."
check "mock-persona: a tool result in is answered with a fixed text" \
  "$(completion mock-persona "[$(system Chat 'x'), $(user hi), $(call c1 some_tool), $(result c1 finished)]" | jq -r '.message.content | startswith("I looked into it with the tool")')" "true"

first=$(completion mock-researcher "[$(system Researcher 'I search the web for you and answer with the sources I found'), $(user 'Who won the football world cup in 2014?')]")
check "mock-researcher: the first turn calls search__web_search (id researcher-call-1)" \
  "$(printf '%s' "$first" | jq -r '[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name] | join(" ")')" \
  "tool_calls researcher-call-1 search__web_search"
check "mock-researcher: the query is the person's words (letters, digits and spaces: a template must not put a quote in JSON)" \
  "$(printf '%s' "$first" | jq -r '.message.tool_calls[0].function.arguments | fromjson | .query')" \
  "Who won the football world cup in 2014"
answer=$(completion mock-researcher "[$(system Researcher x), $(user 'Who won the football world cup in 2014?'), $(call researcher-call-1 search__web_search), $(result researcher-call-1 "$(printf '1. A (mock) — https://example.org/mock-search/world-cup-2014\n   snippet\n2. B — https://example.org/mock-search/2')")]")
check "mock-researcher: the second turn answers with the first link of the results" \
  "$(printf '%s' "$answer" | jq -r '[.finish_reason, .message.content] | join(" | ")')" \
  "stop | I searched the web for you. The best source I found is https://example.org/mock-search/world-cup-2014."
check "mock-researcher: results without a link: no source is given" \
  "$(completion mock-researcher "[$(system Researcher x), $(user q), $(call researcher-call-1 search__web_search), $(result researcher-call-1 'No results.')]" | jq -r .message.content)" \
  "I searched the web for you, but I did not find a source to give you."
check "mock-researcher: a follow-up question (a tool result is in the history, not last) searches again" \
  "$(completion mock-researcher "[$(system Researcher x), $(user first), $(call researcher-call-1 search__web_search), $(result researcher-call-1 '1. A — https://example.org/mock-search/1'), $(user 'And Rust?')]" | jq -r '[.finish_reason, (.message.tool_calls[0].function.arguments | fromjson | .query)] | join(" | ")')" \
  "tool_calls | And Rust"

# `[mock:cards]`: search, read the catalog, show cards and a graph, answer. Each turn is told by the call ids the history holds,
# and a conversation that carries the keyword never reaches the scripts above.
cards_system=$(system Researcher 'I search the web for you and answer with the sources I found')
cards_user=$(user '[mock:cards] what is async rust?')
cards_search_results=$(printf '1. A (mock) — https://example.org/mock-search/async-book\n   x\n2. B — https://example.org/mock-search/async-futures\n   y\n3. C — https://example.org/mock-search/async-tokio\n   z')
t1=$(completion mock-researcher "[$cards_system, $cards_user]")
check "mock-researcher [mock:cards]: the first turn searches for async programming (id cards-call-1)" \
  "$(printf '%s' "$t1" | jq -r '[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .query)] | join(" | ")')" \
  "tool_calls | cards-call-1 | search__web_search | async programming"
t2=$(completion mock-researcher "[$cards_system, $cards_user, $(call cards-call-1 search__web_search), $(result cards-call-1 "$cards_search_results")]")
check "mock-researcher [mock:cards]: the results are in, it reads which components the screen has (ui_catalog, cards-call-2)" \
  "$(printf '%s' "$t2" | jq -r '[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name] | join(" | ")')" \
  "tool_calls | cards-call-2 | ui_catalog"
t3=$(completion mock-researcher "[$cards_system, $cards_user, $(call cards-call-1 search__web_search), $(result cards-call-1 "$cards_search_results"), $(call cards-call-2 ui_catalog), $(result cards-call-2 '{"Cards":{},"Mermaid":{}}')]")
check "mock-researcher [mock:cards]: then it shows (cards-call-3): a Text, a Cards and a Mermaid" \
  "$(printf '%s' "$t3" | jq -r '[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | [.blocks[].component] | join("+"))] | join(" | ")')" \
  "tool_calls | cards-call-3 | show | Text+Cards+Mermaid"
check "mock-researcher [mock:cards]: the three cards carry the links the search returned, and the graph is a graph TD" \
  "$(printf '%s' "$t3" | jq -r '.message.tool_calls[0].function.arguments | fromjson | [([.blocks[] | select(.component == "Cards") | .cards[].url] | join(" ")), (.blocks[] | select(.component == "Mermaid") | .code | startswith("graph TD") | tostring)] | join(" | ")')" \
  "https://example.org/mock-search/async-book https://example.org/mock-search/async-futures https://example.org/mock-search/async-tokio | true"
t4=$(completion mock-researcher "[$cards_system, $cards_user, $(call cards-call-1 search__web_search), $(result cards-call-1 "$cards_search_results"), $(call cards-call-2 ui_catalog), $(result cards-call-2 '{}'), $(call cards-call-3 show), $(result cards-call-3 'Shown to the person.')]")
check "mock-researcher [mock:cards]: once show is answered it says the three links in words" \
  "$(printf '%s' "$t4" | jq -r '[.finish_reason, .message.content] | join(" | ")')" \
  "stop | Here are the three sources I found: https://example.org/mock-search/async-book, https://example.org/mock-search/async-futures and https://example.org/mock-search/async-tokio."
check "mock-researcher [mock:cards]: a refused show (the screen has no Cards) is answered in words too" \
  "$(completion mock-researcher "[$cards_system, $cards_user, $(call cards-call-1 search__web_search), $(result cards-call-1 x), $(call cards-call-2 ui_catalog), $(result cards-call-2 '{}'), $(call cards-call-3 show), $(result cards-call-3 'unknown component Cards')]" | jq -r .finish_reason)" \
  "stop"

# `[mock:websearch]`: the chat with a web search attached to the conversation (dev/tools-e2e.sh). The script reads the functions the agent offers
# the model: with `websearch__web_search` among them (the relayed tool of the thread's endpoint, `<server>__<tool>`) the model calls it, once
# the result is in it names the first link, and without the function it says that no web search is attached, whatever the history holds.
ws_system=$(system Chat 'I chat with you and answer your questions in plain words')
ws_user=$(user '[mock:websearch] Who won the football world cup in 2014?')
ws_with='[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}},{"type":"function","function":{"name":"websearch__web_search","parameters":{"type":"object"}}}]'
ws_without='[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}}]'
ws_results=$(printf '1. A (mock) — https://example.org/mock-search/world-cup-2014\n   Germany won\n2. B — https://example.org/mock-search/world-cup-winners')
ws_call=$(completion mock-persona "[$ws_system, $ws_user]" "$ws_with")
check "mock-persona [mock:websearch]: with the search offered, the first turn calls websearch__web_search (id websearch-call-1)" \
  "$(printf '%s' "$ws_call" | jq -r '[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name] | join(" | ")')" \
  "tool_calls | websearch-call-1 | websearch__web_search"
check "mock-persona [mock:websearch]: the query holds the words the mock search knows (world cup)" \
  "$(printf '%s' "$ws_call" | jq -r '.message.tool_calls[0].function.arguments | fromjson | .query | test("world cup")')" "true"
check "mock-persona [mock:websearch]: the result is in, it answers with the first link" \
  "$(completion mock-persona "[$ws_system, $ws_user, $(call websearch-call-1 websearch__web_search), $(result websearch-call-1 "$ws_results")]" "$ws_with" | jq -r '[.finish_reason, .message.content] | join(" | ")')" \
  "stop | I searched the web with the tool you attached. The best source I found is https://example.org/mock-search/world-cup-2014."
check "mock-persona [mock:websearch]: without the search offered it says that none is attached" \
  "$(completion mock-persona "[$ws_system, $ws_user]" "$ws_without" | jq -r '[.finish_reason, (.message.content | startswith("No web search attached"))] | join(" | ")')" \
  "stop | true"
check "mock-persona [mock:websearch]: with no tools at all it says so too" \
  "$(completion mock-persona "[$ws_system, $ws_user]" | jq -r '.message.content | startswith("No web search attached")')" "true"
check "mock-persona [mock:websearch]: after a detach (a search in the history, none offered) a new question gets the same answer" \
  "$(completion mock-persona "[$ws_system, $ws_user, $(call websearch-call-1 websearch__web_search), $(result websearch-call-1 "$ws_results"), $(user '[mock:websearch] And now?')]" "$ws_without" | jq -r '[.finish_reason, (.message.content | startswith("No web search attached"))] | join(" | ")')" \
  "stop | true"
# Since adam-rs ADR 0097 decision 4 the tools array of a run is fixed at its first call and carried by the runs that continue it: after a detach
# the tool is still in the array, a call to it is refused without reaching the server, and the refusal (a result with no link of the mock
# search) gets the same answer as a tool that is not offered.
check "mock-persona [mock:websearch]: after a detach the tool is still in the array (adam-rs ADR 0097), its call is refused, and the refusal gets the same answer" \
  "$(completion mock-persona "[$ws_system, $ws_user, $(call websearch-call-1 websearch__web_search), $(result websearch-call-1 "$ws_results"), $(assistant 'Done.'), $(user '[mock:websearch] And now?'), $(call websearch-call-1 websearch__web_search), $(result websearch-call-1 'the tool websearch__web_search is not attached to this thread')]" "$ws_with" | jq -r '[.finish_reason, (.message.content | startswith("No web search attached"))] | join(" | ")')" \
  "stop | true"
check "mock-persona [mock:websearch]: with the search offered again, the next question searches again" \
  "$(completion mock-persona "[$ws_system, $ws_user, $(call websearch-call-1 websearch__web_search), $(result websearch-call-1 "$ws_results"), $(assistant 'Done.'), $(user '[mock:websearch] And now?')]" "$ws_with" | jq -r '.message.tool_calls[0].function.name')" \
  "websearch__web_search"
# `[mock:own-search]`: the chat with a server a person added attached to the conversation (dev/user-tools-relay-e2e.sh). The name of the tool has a random id,
# `u-<ten lower-case letters or digits>__web_search`, so the script reads it from the functions it is offered: with one of that shape among them the model calls it
# (whatever the id), once the result is in it names the first link, and without one (the deployment's `websearch__web_search` is not one) it says that no search
# server of the person's own is offered, whatever the history holds.
os_user=$(user '[mock:own-search] Who won the football world cup in 2014?')
os_tool() { jq -cn --arg n "$1" '{type: "function", function: {name: $n, parameters: {type: "object"}}}'; }
os_with="[$(os_tool turn_output), $(os_tool websearch__web_search), $(os_tool u-k3j9x2m1q7__web_search)]"
os_other="[$(os_tool turn_output), $(os_tool u-0a1b2c3d4e__web_search)]"
os_without="[$(os_tool turn_output), $(os_tool websearch__web_search)]"
os_call=$(completion mock-persona "[$ws_system, $os_user]" "$os_with")
check "mock-persona [mock:own-search]: with a person's search offered, the first turn calls it by the name it was offered under (id own-search-call-1)" \
  "$(printf '%s' "$os_call" | jq -r '[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name] | join(" | ")')" \
  "tool_calls | own-search-call-1 | u-k3j9x2m1q7__web_search"
check "mock-persona [mock:own-search]: the query holds the words the mock search knows (world cup)" \
  "$(printf '%s' "$os_call" | jq -r '.message.tool_calls[0].function.arguments | fromjson | .query | test("world cup")')" "true"
check "mock-persona [mock:own-search]: another id, another name: the script reads it from the request, it does not know one" \
  "$(completion mock-persona "[$ws_system, $os_user]" "$os_other" | jq -r '.message.tool_calls[0].function.name')" "u-0a1b2c3d4e__web_search"
os_results=$(printf '1. A (mock) — https://example.org/mock-search/world-cup-2014\n   Germany won\n2. B — https://example.org/mock-search/world-cup-winners')
check "mock-persona [mock:own-search]: the result is in, it answers with the first link" \
  "$(completion mock-persona "[$ws_system, $os_user, $(call own-search-call-1 u-k3j9x2m1q7__web_search), $(result own-search-call-1 "$os_results")]" "$os_with" | jq -r '[.finish_reason, .message.content] | join(" | ")')" \
  "stop | I searched with the server you added. The best source I found is https://example.org/mock-search/world-cup-2014."
check "mock-persona [mock:own-search]: without one of a person's offered (the deployment's websearch is not one) it says that none is offered" \
  "$(completion mock-persona "[$ws_system, $os_user]" "$os_without" | jq -r '[.finish_reason, (.message.content | startswith("No search server of your own is offered"))] | join(" | ")')" \
  "stop | true"
check "mock-persona [mock:own-search]: with no tools at all it says so too" \
  "$(completion mock-persona "[$ws_system, $os_user]" | jq -r '.message.content | startswith("No search server of your own is offered")')" "true"
check "mock-persona [mock:own-search]: after a detach (a call in the history, none offered) a new question gets the same answer" \
  "$(completion mock-persona "[$ws_system, $os_user, $(call own-search-call-1 u-k3j9x2m1q7__web_search), $(result own-search-call-1 "$os_results"), $(assistant 'Done.'), $(user '[mock:own-search] And now?')]" "$os_without" | jq -r '.message.content | startswith("No search server of your own is offered")')" "true"
check "mock-persona [mock:own-search]: offered again, the next question searches again" \
  "$(completion mock-persona "[$ws_system, $os_user, $(call own-search-call-1 u-k3j9x2m1q7__web_search), $(result own-search-call-1 "$os_results"), $(assistant 'Done.'), $(user '[mock:own-search] And now?')]" "$os_with" | jq -r '.message.tool_calls[0].function.name')" \
  "u-k3j9x2m1q7__web_search"
check "mock-persona [mock:own-search]: two of a person's in the array (one attached later, appended: adam-rs ADR 0097 decision 4), the newest is called" \
  "$(completion mock-persona "[$ws_system, $os_user]" "[$(os_tool turn_output), $(os_tool u-0a1b2c3d4e__web_search), $(os_tool window_look), $(os_tool u-k3j9x2m1q7__web_search)]" | jq -r '.message.tool_calls[0].function.name')" \
  "u-k3j9x2m1q7__web_search"
check "mock-persona [mock:own-search]: a refused call (a result with no link: the tool is no longer attached, or not permitted) gets the words of none offered" \
  "$(completion mock-persona "[$ws_system, $os_user, $(call own-search-call-1 u-k3j9x2m1q7__web_search), $(result own-search-call-1 'the tool is not attached to this thread')]" "$os_with" | jq -r '[.finish_reason, (.message.content | startswith("No search server of your own is offered"))] | join(" | ")')" \
  "stop | true"
check "mock-persona [mock:websearch] is not [mock:own-search]: a person's tool offered beside the deployment's, the websearch script calls the deployment's" \
  "$(completion mock-persona "[$ws_system, $ws_user]" "$os_with" | jq -r '.message.tool_calls[0].function.name')" "websearch__web_search"
# `[mock:window]`: the chat's model that drives a window of the orchestrator's window tools (dev/windows-e2e.sh): offered `window_open` it opens
# `http://93.184.216.34/`, with the open result in it looks at the window it names, with the look result in it closes that same window (the id is read
# from the open result three messages back, which is how a model holds it), with the close result in it says it is done, and without `window_open`
# offered it says that none is.
win_user=$(user '[mock:window] open a page, look at it and close it')
win_with="[$(os_tool turn_output), $(os_tool window_open), $(os_tool window_look)]"
win_open_result='{"window":"w-7","frame":{"mediaType":"image/png","width":1280,"height":800,"scale":1,"url":"artifact:fake-7","at":"2026-01-01T00:00:00Z"}}'
win_look_result='{"frame":{"mediaType":"image/png","width":1280,"height":800,"scale":1,"url":"artifact:fake-7","at":"2026-01-01T00:00:00Z"}}'
win_opened="[$ws_system, $win_user, $(call window-call-open window_open), $(result window-call-open "$win_open_result")]"
win_looked="[$ws_system, $win_user, $(call window-call-open window_open), $(result window-call-open "$win_open_result"), $(call window-call-look window_look), $(result window-call-look "$win_look_result")]"
win_closed="[$ws_system, $win_user, $(call window-call-open window_open), $(result window-call-open "$win_open_result"), $(call window-call-look window_look), $(result window-call-look "$win_look_result"), $(call window-call-close window_close), $(result window-call-close '{"closed":true}')]"
check "mock-persona [mock:window]: with window_open offered, the first turn opens a window on the public address (id window-call-open)" \
  "$(completion mock-persona "[$ws_system, $win_user]" "$win_with" | jq -r '[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .url)] | join(" | ")')" \
  "tool_calls | window-call-open | window_open | http://93.184.216.34/"
check "mock-persona [mock:window]: with the open result in, it looks at the window the result names" \
  "$(completion mock-persona "$win_opened" "$win_with" | jq -r '[.finish_reason, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .window)] | join(" | ")')" \
  "tool_calls | window_look | w-7"
check "mock-persona [mock:window]: with the look result in, it closes the window the open result named, not another" \
  "$(completion mock-persona "$win_looked" "$win_with" | jq -r '[.finish_reason, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .window)] | join(" | ")')" \
  "tool_calls | window_close | w-7"
check "mock-persona [mock:window]: with the close result in, it says it opened, looked and closed" \
  "$(completion mock-persona "$win_closed" "$win_with" | jq -r '[.finish_reason, (.message.content | startswith("I opened a window, looked at it and closed it."))] | join(" | ")')" \
  "stop | true"
check "mock-persona [mock:window]: without window_open offered it says that no window tool is offered" \
  "$(completion mock-persona "[$ws_system, $win_user]" "$os_without" | jq -r '[.finish_reason, (.message.content | startswith("No window tools are offered"))] | join(" | ")')" \
  "stop | true"
check "mock-persona [mock:window]: with no tools at all it says so too" \
  "$(completion mock-persona "[$ws_system, $win_user]" | jq -r '.message.content | startswith("No window tools are offered")')" "true"
check "mock-persona: without the keyword the search is ignored: a greeting, whatever is offered" \
  "$(completion mock-persona "[$ws_system, $(user hi)]" "$ws_with" | jq -r '.message.content | startswith("Hi! I'"'"'m Chat.")')" "true"

# The twins. The agents stream their model calls (adam-rs cf6ddbb: `"stream": true`, with the usage chunk asked for), so every script above has
# an SSE twin, one priority above it. Each probe is played both ways with the same messages, and what a client assembles from the stream (the
# content deltas joined, the argument deltas of each tool call joined, the finish reason) must equal what the plain script answers, so a twin
# cannot drift from its original; the stream must also be a text/event-stream that ends with [DONE], and a text must arrive in several deltas.
# streamed MODEL_NAME MESSAGES_JSON: the request with "stream": true, assembled as a client does, as {finish, content, deltas, calls}.
streamed() {
  jq -cn --arg m "$1" --argjson msgs "$2" --argjson tools "${3:-null}" '{model: $m, messages: $msgs, stream: true, stream_options: {include_usage: true}} + (if $tools == null then {} else {tools: $tools} end)' |
    curl -sS -X POST "$MODEL/v1/chat/completions" -H 'content-type: application/json' --data-binary @- |
    sed -n 's/^data: //p' | grep -v '^\[DONE\]' |
    jq -cs '[.[] | select((.choices | length) > 0) | .choices[0]] as $cs | {
      finish: ([$cs[].finish_reason | select(. != null)] | last),
      content: ([$cs[].delta.content // empty] | join("")),
      deltas: ([$cs[].delta.content // empty | select(. != "")] | length),
      calls: ([$cs[].delta.tool_calls // [] | .[]] | group_by(.index)
        | map({id: (map(.id // empty) | first), name: (map(.function.name // empty) | first), args: (map(.function.arguments // "") | join(""))}))}'
}
# plain_shape MODEL_NAME MESSAGES_JSON: the plain answer, in the shape `streamed` assembles (without `deltas`).
plain_shape() {
  completion "$1" "$2" "${3:-}" | jq -c '{finish: .finish_reason, content: (.message.content // ""),
    calls: [(.message.tool_calls // [])[] | {id, name: .function.name, args: .function.arguments}]}'
}
# twin DESCRIPTION MODEL_NAME MESSAGES_JSON [MIN_DELTAS [TOOLS_JSON]]: the twin says what the plain script says (and a text arrives in at least MIN_DELTAS pieces).
twin() {
  _s=$(streamed "$2" "$3" "${5:-}")
  check "twin, $1: the stream assembles to the plain answer" \
    "$(printf '%s' "$_s" | jq -c 'del(.deltas)')" "$(plain_shape "$2" "$3" "${5:-}")"
  if [ -n "${4:-}" ]; then
    check "twin, $1: the text arrives in at least $4 deltas" "$(printf '%s' "$_s" | jq -r --argjson n "$4" '.deltas >= $n')" "true"
  fi
}

persona_system=$(system Chat 'I chat with you and answer your questions in plain words')
curl -sS -X POST "$MODEL/v1/chat/completions" -D "$TMPH" -o "$TMPB" -H 'content-type: application/json' \
  -d "$(jq -cn --argjson msgs "[$persona_system, $(user hi)]" '{model: "mock-persona", messages: $msgs, stream: true, stream_options: {include_usage: true}}')"
check "twin: a streaming request is a text/event-stream, with the usage chunk, ending with [DONE]" \
  "$(grep -qi '^content-type: text/event-stream' "$TMPH" && echo sse || echo other) $(grep -q '^data: {.*"usage":{' "$TMPB" && echo usage || echo no-usage) $(tail -n 2 "$TMPB" | grep -q '^data: \[DONE\]' && echo finished || echo unfinished)" \
  "sse usage finished"
twin "mock-persona greets" mock-persona "[$persona_system, $(user hi)]" 2
twin "mock-persona, a fourth agent's own name and summary" mock-persona "[$(system 'Dr Who-2' 'I help with the chores'), $(user 'what can you do?')]" 2
twin "mock-persona, a tool result in" mock-persona "[$persona_system, $(user hi), $(call c1 some_tool), $(result c1 finished)]" 2
research_system=$(system Researcher 'I search the web for you and answer with the sources I found')
twin "mock-researcher searches" mock-researcher "[$research_system, $(user 'Who won the football world cup in 2014?')]"
twin "mock-researcher answers with the first link" mock-researcher \
  "[$research_system, $(user 'Who won the football world cup in 2014?'), $(call researcher-call-1 search__web_search), $(result researcher-call-1 "$(printf '1. A (mock) — https://example.org/mock-search/world-cup-2014\n   snippet\n2. B — https://example.org/mock-search/2')")]" 2
twin "mock-researcher, no link in the results" mock-researcher \
  "[$research_system, $(user q), $(call researcher-call-1 search__web_search), $(result researcher-call-1 'No results.')]" 2
twin "mock-researcher, a follow-up question searches again" mock-researcher \
  "[$research_system, $(user first), $(call researcher-call-1 search__web_search), $(result researcher-call-1 '1. A — https://example.org/mock-search/1'), $(user 'And Rust?')]"
twin "mock-researcher [mock:cards], search" mock-researcher "[$cards_system, $cards_user]"
twin "mock-researcher [mock:cards], ui_catalog" mock-researcher \
  "[$cards_system, $cards_user, $(call cards-call-1 search__web_search), $(result cards-call-1 "$cards_search_results")]"
twin "mock-researcher [mock:cards], show (the arguments arrive in several deltas)" mock-researcher \
  "[$cards_system, $cards_user, $(call cards-call-1 search__web_search), $(result cards-call-1 "$cards_search_results"), $(call cards-call-2 ui_catalog), $(result cards-call-2 '{"Cards":{},"Mermaid":{}}')]"
check "twin, mock-researcher [mock:cards], show: the arguments of the call are cut into several deltas" \
  "$(jq -cn --argjson msgs "[$cards_system, $cards_user, $(call cards-call-1 search__web_search), $(result cards-call-1 "$cards_search_results"), $(call cards-call-2 ui_catalog), $(result cards-call-2 '{}')]" '{model: "mock-researcher", messages: $msgs, stream: true}' |
     curl -sS -X POST "$MODEL/v1/chat/completions" -H 'content-type: application/json' --data-binary @- |
     sed -n 's/^data: //p' | grep -v '^\[DONE\]' | jq -s '[.[] | select((.choices | length) > 0) | .choices[0].delta.tool_calls // [] | .[] | select(.function.arguments != "")] | length > 2')" "true"
twin "mock-researcher [mock:cards], the words" mock-researcher \
  "[$cards_system, $cards_user, $(call cards-call-1 search__web_search), $(result cards-call-1 "$cards_search_results"), $(call cards-call-2 ui_catalog), $(result cards-call-2 '{}'), $(call cards-call-3 show), $(result cards-call-3 'Shown to the person.')]" 2
twin "mock-persona [mock:websearch], search" mock-persona "[$ws_system, $ws_user]" "" "$ws_with"
twin "mock-persona [mock:websearch], the words with the first link" mock-persona \
  "[$ws_system, $ws_user, $(call websearch-call-1 websearch__web_search), $(result websearch-call-1 "$ws_results")]" 2 "$ws_with"
twin "mock-persona [mock:websearch], none attached" mock-persona "[$ws_system, $ws_user]" 2 "$ws_without"
twin "mock-persona [mock:websearch], a refused call" mock-persona \
  "[$ws_system, $ws_user, $(call websearch-call-1 websearch__web_search), $(result websearch-call-1 'the tool websearch__web_search is not attached to this thread')]" 2 "$ws_with"
twin "mock-persona [mock:own-search], search (the name is read from the request in the stream too)" mock-persona "[$ws_system, $os_user]" "" "$os_with"
twin "mock-persona [mock:own-search], another id" mock-persona "[$ws_system, $os_user]" "" "$os_other"
twin "mock-persona [mock:own-search], the words with the first link" mock-persona \
  "[$ws_system, $os_user, $(call own-search-call-1 u-k3j9x2m1q7__web_search), $(result own-search-call-1 "$os_results")]" 2 "$os_with"
twin "mock-persona [mock:own-search], none offered" mock-persona "[$ws_system, $os_user]" 2 "$os_without"
twin "mock-persona [mock:own-search], the newest of two is called" mock-persona "[$ws_system, $os_user]" "" "[$(os_tool u-0a1b2c3d4e__web_search), $(os_tool u-k3j9x2m1q7__web_search)]"
twin "mock-persona [mock:own-search], a refused call" mock-persona \
  "[$ws_system, $os_user, $(call own-search-call-1 u-k3j9x2m1q7__web_search), $(result own-search-call-1 'the tool is not attached to this thread')]" 2 "$os_with"
twin "mock-persona [mock:window], open" mock-persona "[$ws_system, $win_user]" "" "$win_with"
twin "mock-persona [mock:window], look (the id is read from the request in the stream too)" mock-persona "$win_opened" "" "$win_with"
twin "mock-persona [mock:window], close (the id of the open result, three messages back)" mock-persona "$win_looked" "" "$win_with"
twin "mock-persona [mock:window], the words" mock-persona "$win_closed" 2 "$win_with"
twin "mock-persona [mock:window], none offered" mock-persona "[$ws_system, $win_user]" 2 "$os_without"
check "twin: a request that does not ask for a stream still gets the plain JSON answer" \
  "$(completion mock-persona "[$persona_system, $(user hi)]" | jq -r '.message.content | startswith("Hi! I'"'"'m Chat.")')" "true"

# `[mock:slow]`: the chat's model that takes its time (dev/steer-e2e.sh), in two phases. Phase 1: a request whose LAST message is the person's and
# carries the keyword is answered at once with a few words and a call of `ui_catalog` (read-only, no arguments): the words are what adam says
# mid-turn as a `working` status (it reports `submitted` until a turn commits), and the orchestrator steers only a task it has seen working. Phase 2:
# the request that carries the tool's result (the last message), in a conversation that says `[mock:slow]`, is answered in 20 s, plain and as a
# stream, with "Still working on it, one moment."; so the task is `working` long enough to be steered or stopped. The plain answer comes whole
# after 20 s; the stream starts at once and dribbles its chunks over the 20 s (WireMock's chunkedDribbleDelay), so the agent says it is working
# while the call is in flight. Every other request (the steered words last, or the new message after a Stop & send, with the keyword still in
# the history) is answered at once, in role, as any other. The two slow probes run side by side.
slow_user=$(user '[mock:slow] take your time')
slow_tool_history="[$ws_system, $slow_user, $(call slow-call-1 ui_catalog), $(result slow-call-1 '{}')]"
slow_probe() { # slow_probe NAME STREAM: the request in the background; the body in $TMPD/NAME, the seconds it took in $TMPD/NAME.time
  jq -cn --argjson stream "$2" --argjson msgs "$slow_tool_history" '{model: "mock-persona", messages: $msgs, stream: $stream}' |
    curl -sS --max-time 60 -X POST "$MODEL/v1/chat/completions" -H 'content-type: application/json' --data-binary @- \
      -o "$TMPD/$1" -w '%{time_total}' >"$TMPD/$1.time" &
}
slow_probe plain false
slow_probe stream true
wait
for _n in plain stream; do
  check "mock-persona [mock:slow]: the $_n answer comes after at least 15 s (it took $(cat "$TMPD/$_n.time")s)" \
    "$(awk -v t="$(cat "$TMPD/$_n.time")" 'BEGIN { print (t >= 15 && t < 40) ? "slow" : "not slow" }')" "slow"
done
check "mock-persona [mock:slow]: the plain answer says it is still working" \
  "$(jq -r '.choices[0] | [.finish_reason, .message.content] | join(" | ")' "$TMPD/plain")" "stop | Still working on it, one moment."
check "twin, mock-persona [mock:slow]: the stream assembles to the same words" \
  "$(sed -n 's/^data: //p' "$TMPD/stream" | grep -v '^\[DONE\]' | jq -rs '[.[] | select((.choices | length) > 0) | .choices[0] | (.delta.content // empty, (.finish_reason // empty | "[" + . + "]"))] | join("")')" \
  "Still working on it, one moment.[stop]"
check "mock-persona [mock:slow], phase 1: the first message is answered at once with a call of ui_catalog (slow-call-1)" \
  "$(completion mock-persona "[$ws_system, $slow_user]" | jq -r '[.finish_reason, (.message.tool_calls[0] | [.id, .function.name, .function.arguments] | join(" "))] | join(" | ")')" \
  "tool_calls | slow-call-1 ui_catalog {}"
twin "mock-persona [mock:slow], phase 1: the tool call" mock-persona "[$ws_system, $slow_user]"
check "mock-persona [mock:slow]: a tool result in a conversation without the keyword is not slow (the usual tool-result answer, at once)" \
  "$(completion mock-persona "[$ws_system, $(user hi), $(call c1 ui_catalog), $(result c1 '{}')]" | jq -r '.message.content | startswith("I looked into it with the tool")')" "true"
steered_history="[$ws_system, $slow_user, $(call slow-call-1 ui_catalog), $(result slow-call-1 '{}'), $(assistant 'Still working on it, one moment.'), $(user 'you were wrong since line 1')]"
check "mock-persona [mock:slow]: the next request of the conversation (a steered message last, the keyword in the history) is answered in role" \
  "$(completion mock-persona "$steered_history" | jq -r '.message.content | startswith("Hi! I'"'"'m Chat.")')" "true"
twin "mock-persona [mock:slow], the request after a steer is not slow" mock-persona "$steered_history" 2
stopped_history="[$ws_system, $slow_user, $(call slow-call-1 ui_catalog), $(result slow-call-1 '{}'), $(user 'do something else')]"
check "mock-persona [mock:slow]: after a Stop & send the new message (the cancelled task's first message and its tool step in front of it) is answered in role" \
  "$(completion mock-persona "$stopped_history" | jq -r '.message.content | startswith("Hi! I'"'"'m Chat.")')" "true"
twin "mock-persona [mock:slow], the request after a Stop & send is not slow" mock-persona "$stopped_history" 2

# `[mock:think]`: the chat's model in thinking mode (dev/reasoning-e2e.sh, ADR 0044): a request whose LAST message is the person's and carries the keyword
# is answered with `reasoning_content` first and the words after it, plain (a member of the message) and as a stream (deltas, the reasoning's before the
# content's). Without the keyword nothing reasons.
think_user=$(user '[mock:think] say something short')
think_plain=$(completion mock-persona "[$persona_system, $think_user]")
check "mock-persona [mock:think]: the plain answer has the reasoning in reasoning_content and the words in content, apart" \
  "$(printf '%s' "$think_plain" | jq -r '[.finish_reason, (.message.reasoning_content | startswith("The person wants a short answer.")), (.message.content | startswith("Thinking is on: ")), (.message.content | contains("person wants") | not)] | join(" | ")')" \
  "stop | true | true | true"
think_stream=$(jq -cn --argjson msgs "[$persona_system, $think_user]" '{model: "mock-persona", messages: $msgs, stream: true, stream_options: {include_usage: true}}' |
  curl -sS -X POST "$MODEL/v1/chat/completions" -H 'content-type: application/json' --data-binary @- |
  sed -n 's/^data: //p' | grep -v '^\[DONE\]' |
  jq -cs '[.[] | select((.choices | length) > 0) | .choices[0].delta] as $ds | {
    reasoning: ([$ds[].reasoning_content // empty] | join("")),
    content: ([$ds[].content // empty] | join("")),
    reasoning_deltas: ([$ds[].reasoning_content // empty | select(. != "")] | length),
    reasoning_last_before_content: (([$ds | to_entries[] | select((.value.reasoning_content // "") != "") | .key] | max) < ([$ds | to_entries[] | select((.value.content // "") != "") | .key] | min))}')
check "twin, mock-persona [mock:think]: the stream assembles to the plain answer, reasoning and words each" \
  "$(printf '%s' "$think_stream" | jq -c '[.reasoning, .content]')" \
  "$(printf '%s' "$think_plain" | jq -c '[.message.reasoning_content, .message.content]')"
check "twin, mock-persona [mock:think]: the reasoning arrives in several deltas, all before the first word" \
  "$(printf '%s' "$think_stream" | jq -r '[(.reasoning_deltas >= 2), .reasoning_last_before_content] | join(" ")')" "true true"
check "mock-persona [mock:think]: without the keyword nothing reasons" \
  "$(completion mock-persona "[$persona_system, $(user hi)]" | jq -r '.message | has("reasoning_content")')" "false"

# The orchestrator's own model calls (the title, the description and the suggestions of a thread, ADR 0035, ADR 0123) speak the OpenAI
# **Responses** API, as `orch-model-openai` does: `POST {base}/responses` with {model, instructions, input, max_output_tokens, stream: false,
# store: false}, the person's signed prompt in `Prompt-User-Signature` and `Prompt-Binding`, and no `Authorization`. The stubs refuse a
# call without the two headers or with a key, as the gateway behind the orchestrator does, so a probe sends them (placeholders: nothing here
# verifies them).
signed_prompt_headers='-H Prompt-User-Signature:probe-envelope-0123456789 -H Prompt-Binding:probe-binding-0123456789'
# responded MODEL_NAME USER_TEXT [PATH]: the body of a Responses call as the orchestrator makes it, and the text of its answer, or `HTTP code`
# when it is not a 200. PATH is /v1/responses (the endpoint `default`) or /responses (the endpoint `small`).
responded() {
  _out=$(mktemp)
  # shellcheck disable=SC2086
  _code=$(jq -cn --arg m "$1" --arg u "$2" '{model: $m, instructions: "Reply with a 3 to 6 word title", input: $u, max_output_tokens: 120, stream: false, store: false}' |
    curl -sS -o "$_out" -w '%{http_code}' -X POST "$MODEL${3:-/v1/responses}" -H 'content-type: application/json' $signed_prompt_headers --data-binary @-)
  if [ "$_code" = 200 ]; then
    jq -r '[.output[] | select(.type == "message") | .content[] | select(.type == "output_text") | .text] | join("")' "$_out"
  else
    echo "HTTP $_code"
  fi
  rm -f "$_out"
}

# `mock-title`: the orchestrator's own model call (the title of a thread, ADR 0005): a title, "no topic yet", a failing model and
# a model that answers in Chinese (once, or always),
# chosen by the markers in the conversation it is shown. The agents' mocks above never answer it, and it never answers theirs.
check "mock-title: any conversation is titled \"Mock thread title\"" \
  "$(responded mock-title 'Title this conversation.
```conversation
user: hello
agent: hi there
```')" \
  "Mock thread title"
check "mock-title: [mock:untitled] in the conversation says NONE (no topic yet)" \
  "$(responded mock-title '```conversation
user: [mock:untitled] hello
```')" \
  "NONE"
check "mock-title: [mock:title-error] in the conversation is a 500" \
  "$(responded mock-title '```conversation
user: [mock:title-error] hello
```')" "HTTP 500"
# a model that drifts into Chinese, once (a WireMock scenario: its state is reset here and after), and one that is right to
curl -sS -X POST "$MODEL/__admin/scenarios/reset" -o /dev/null
chinese_text='```conversation
user: [mock:title-chinese] Please fix the login page
```
Write the title in English.'
check "mock-title: the first ask about [mock:title-chinese] is answered in Chinese" \
  "$(responded mock-title "$chinese_text")" "绘图导出问题"
check "mock-title: the next ask about it is the default title (the Chinese answer is given once)" \
  "$(responded mock-title "$chinese_text")" "Mock thread title"
check "mock-title: [mock:title-zh] in the conversation is always titled in Chinese" \
  "$(responded mock-title '```conversation
user: [mock:title-zh] 请修复登录页面
```')" "登录页面修复"
check "mock-title: [mock:title-slow] in the conversation is titled \"Slow mock title\", after six seconds (dev/delete-e2e.sh deletes the thread meanwhile)" \
  "$(_started=$(date +%s)
    _title=$(responded mock-title '```conversation
user: [mock:title-slow] hello
```')
    echo "$_title $(( $(date +%s) - _started >= 5 ))")" \
  "Slow mock title 1"
curl -sS -X POST "$MODEL/__admin/scenarios/reset" -o /dev/null
check "mock-title: the base path may be /responses as well as /v1/responses" \
  "$(responded mock-title hello /responses)" \
  "Mock thread title"
# `mock-description`: the orchestrator's second utility task (the description of a thread, ADR 0035): a description, "nothing to
# describe yet" and a failing model, chosen by the markers in the conversation it is shown. The orchestrator reaches it at the
# endpoint `small` (`http://mock-model:8080`, no `/v1`), so the path without `/v1` is the one that matters here.
description_text='Describe this conversation.
```conversation
user: hello
agent: hi there
```
Write the description in English.'
check "mock-description: any conversation is described as \"Mock thread description.\" (at /responses, the endpoint small)" \
  "$(responded mock-description "$description_text" /responses)" \
  "Mock thread description."
check "mock-description: and at /v1/responses too" \
  "$(responded mock-description "$description_text")" \
  "Mock thread description."
check "mock-description: [mock:undescribed] in the conversation says NONE (nothing to describe yet)" \
  "$(responded mock-description '```conversation
user: [mock:undescribed] hello
```' /responses)" \
  "NONE"
check "mock-description: [mock:description-error] in the conversation is a 500" \
  "$(responded mock-description '```conversation
user: [mock:description-error] hello
```' /responses)" "HTTP 500"
check "mock-description: the title model does not answer for it, nor it for the title (the model name decides)" \
  "$(responded mock-title '```conversation
user: [mock:undescribed] hello
```' /responses)" \
  "Mock thread title"
check "mock-suggestions: three next things, one per line" \
  "$(responded mock-suggestions 'Suggest what the person could say next.' /responses | wc -l | tr -d ' ')" "3"

# `[mock:football]`: the chat's model in the football example (dev/mentions-e2e.sh). When the thread's tools offer `ask_agent` it asks the three
# agents the person mentioned, one call a turn and in order (`mock-researcher`, `mock-browser`, `mock-coder`), and each turn is told by the
# id of the call whose result ends the history (`fb-call-N`), as the other scripts are. The last turn names the three answers, and it takes them
# from the results in the history (the probe's answers are not the ones the stack's agents give), so a result that did not go back to the model
# shows as "(missing)". Without `ask_agent` among its tools it says so. The script's own words never hold a keyword of `mock-coder` (the
# WireMock `mock-agent`) besides the marker, and the model's message to it carries the researcher's and the browser's answers.
fb_system=$(system Chat 'I chat with you and answer your questions in plain words')
fb_user=$(user 'Help me understand football in Europe from 2011 till 2019. @researcher first, @browser pictures, then @coder plots. [mock:football]')
fb_with='[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}},{"type":"function","function":{"name":"ask_agent","parameters":{"type":"object"}}}]'
fb_without='[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}}]'
fb_data='Data: probe seasons (probe.csv).'
fb_pics='Pictures: probe photographs, https://example.org/probe.jpg.'
fb_plot='Plot: probe figure in probe.png.'
fb_h1=$(printf '%s, %s, %s' "$fb_system" "$fb_user" "$(call fb-call-1 ask_agent), $(result fb-call-1 "$fb_data")")
fb_h2="$fb_h1, $(call fb-call-2 ask_agent), $(result fb-call-2 "$fb_pics")"
fb_h3="$fb_h2, $(call fb-call-3 ask_agent), $(result fb-call-3 "$fb_plot")"
fb_t1=$(completion mock-persona "[$fb_system, $fb_user]" "$fb_with")
check "mock-persona [mock:football]: the first turn asks the researcher (ask_agent, fb-call-1)" \
  "$(printf '%s' "$fb_t1" | jq -r '[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .agent)] | join(" | ")')" \
  "tool_calls | fb-call-1 | ask_agent | mock-researcher"
check "mock-persona [mock:football]: the arguments are exactly agent and message, and the message is a request, not a marker" \
  "$(printf '%s' "$fb_t1" | jq -r '.message.tool_calls[0].function.arguments | fromjson | [(keys | join(",")), (.message | startswith("Find data on football"))] | join(" | ")')" \
  "agent,message | true"
fb_t2=$(completion mock-persona "[$fb_h1]" "$fb_with")
check "mock-persona [mock:football]: the researcher's result is in, the second turn asks the browser (fb-call-2)" \
  "$(printf '%s' "$fb_t2" | jq -r '[.finish_reason, .message.tool_calls[0].id, (.message.tool_calls[0].function.arguments | fromjson | .agent)] | join(" | ")')" \
  "tool_calls | fb-call-2 | mock-browser"
fb_t3=$(completion mock-persona "[$fb_h2]" "$fb_with")
check "mock-persona [mock:football]: the browser's result is in, the third turn asks the coder (fb-call-3)" \
  "$(printf '%s' "$fb_t3" | jq -r '[.finish_reason, .message.tool_calls[0].id, (.message.tool_calls[0].function.arguments | fromjson | .agent)] | join(" | ")')" \
  "tool_calls | fb-call-3 | mock-coder"
check "mock-persona [mock:football]: the message to the coder carries the researcher's and the browser's answers and the marker its mock answers on" \
  "$(printf '%s' "$fb_t3" | jq -r --arg d "$fb_data" --arg p "$fb_pics" '.message.tool_calls[0].function.arguments | fromjson | .message | [contains($d), contains($p), endswith("[mock:football]")] | join(" ")')" \
  "true true true"
check "mock-persona [mock:football]: the last turn says all three answers, from the results" \
  "$(completion mock-persona "[$fb_h3]" "$fb_with" | jq -r --arg d "$fb_data" --arg p "$fb_pics" --arg l "$fb_plot" '[.finish_reason, (.message.content | contains($d) and contains($p) and contains($l))] | join(" | ")')" \
  "stop | true"
check "mock-persona [mock:football]: an answer that is not in the history shows as (missing), never as an invented one" \
  "$(completion mock-persona "[$fb_h2, $(call fb-call-3 ask_agent), $(result fb-call-3 'nothing useful')]" "$fb_with" | jq -r '.message.content | contains("Plot: (missing)")')" "true"
check "mock-persona [mock:football]: with no ask_agent among the tools it says nobody was asked, and calls nothing" \
  "$(completion mock-persona "[$fb_system, $fb_user]" "$fb_without" | jq -r '[.finish_reason, (.message.content | startswith("ask_agent was not offered")), (.message.tool_calls // [] | length)] | join(" | ")')" \
  "stop | true | 0"
twin "mock-persona [mock:football], ask the researcher" mock-persona "[$fb_system, $fb_user]" "" "$fb_with"
twin "mock-persona [mock:football], ask the browser" mock-persona "[$fb_h1]" "" "$fb_with"
twin "mock-persona [mock:football], ask the coder with both answers" mock-persona "[$fb_h2]" "" "$fb_with"
twin "mock-persona [mock:football], the three answers" mock-persona "[$fb_h3]" 2 "$fb_with"
twin "mock-persona [mock:football], ask_agent not offered" mock-persona "[$fb_system, $fb_user]" 2 "$fb_without"

# `[mock:team-read]` and `[mock:team-summary]`: the lead of the team example (dev/team-lead-e2e.sh, `mock-team-lead`, the model of the `team-lead` folder agent). When
# the thread's tools offer `read_thread` it reads the steps of the thread 30 times, one call a turn (`tl-1` to `tl-30`; 30 tool steps are 60 events, which is
# what the summary needs), and says so; a message that holds `[mock:team-summary]` asks for the summary (`tl-sum`) and names what it says, taken from the result
# (`(no summary)` when the result has none). Without `read_thread` it says so. Each turn is played with its SSE twin.
tl_system=$(system Lead 'I lead a team')
tl_read=$(user 'Read the thread. [mock:team-read]')
tl_sum_user=$(user 'Summarise the thread. [mock:team-summary]')
tl_with='[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}},{"type":"function","function":{"name":"read_thread","parameters":{"type":"object"}}}]'
tl_h1=$(printf '%s, %s, %s' "$tl_system" "$tl_read" "$(call tl-1 read_thread), $(result tl-1 '{"pieces":[]}')")
tl_h29=$(printf '%s, %s' "$tl_system" "$tl_read")
for n in $(seq 1 29); do tl_h29="$tl_h29, $(call "tl-$n" read_thread), $(result "tl-$n" '{"pieces":[]}')"; done
tl_h30="$tl_h29, $(call tl-30 read_thread), $(result tl-30 '{"pieces":[]}')"
check "mock-team-lead [mock:team-read]: the first turn reads the steps (read_thread, tl-1)" \
  "$(completion mock-team-lead "[$tl_system, $tl_read]" "$tl_with" | jq -r '[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .include)] | join(" | ")')" \
  "tool_calls | tl-1 | read_thread | steps"
check "mock-team-lead [mock:team-read]: the result of tl-1 is in, the next turn is tl-2" \
  "$(completion mock-team-lead "[$tl_h1]" "$tl_with" | jq -r '[.finish_reason, .message.tool_calls[0].id] | join(" | ")')" "tool_calls | tl-2"
check "mock-team-lead [mock:team-read]: the result of tl-29 is in, the next turn is tl-30" \
  "$(completion mock-team-lead "[$tl_h29]" "$tl_with" | jq -r '[.finish_reason, .message.tool_calls[0].id] | join(" | ")')" "tool_calls | tl-30"
check "mock-team-lead [mock:team-read]: the result of tl-30 is in, it says it read 30 times and calls nothing" \
  "$(completion mock-team-lead "[$tl_h30]" "$tl_with" | jq -r '[.finish_reason, (.message.content | contains("30 times")), (.message.tool_calls // [] | length)] | join(" | ")')" "stop | true | 0"
check "mock-team-lead [mock:team-read]: with no read_thread among the tools it says so, and calls nothing" \
  "$(completion mock-team-lead "[$tl_system, $tl_read]" "$fb_without" | jq -r '[.finish_reason, (.message.content | startswith("read_thread was not offered")), (.message.tool_calls // [] | length)] | join(" | ")')" "stop | true | 0"
check "mock-team-lead [mock:team-summary]: the message asks for the summary, even after the steps were read (tl-sum)" \
  "$(completion mock-team-lead "[$tl_h30, $tl_sum_user]" "$tl_with" | jq -r '[.finish_reason, .message.tool_calls[0].id, (.message.tool_calls[0].function.arguments | fromjson | .include)] | join(" | ")')" \
  "tool_calls | tl-sum | summary"
tl_sum_h="$tl_h30, $tl_sum_user, $(call tl-sum read_thread)"
check "mock-team-lead [mock:team-summary]: the summary is in, it says what the result holds" \
  "$(completion mock-team-lead "[$tl_sum_h, $(result tl-sum '{"summary":{"text":"Mock thread description."}}')]" "$tl_with" | jq -r '[.finish_reason, (.message.content | contains("The summary says: Mock thread description."))] | join(" | ")')" "stop | true"
check "mock-team-lead [mock:team-summary]: a result with no summary shows as (no summary), never as an invented one" \
  "$(completion mock-team-lead "[$tl_sum_h, $(result tl-sum 'this thread is too short to summarise')]" "$tl_with" | jq -r '.message.content | contains("(no summary)")')" "true"
twin "mock-team-lead [mock:team-read], the first read" mock-team-lead "[$tl_system, $tl_read]" "" "$tl_with"
twin "mock-team-lead [mock:team-read], a later read" mock-team-lead "[$tl_h1]" "" "$tl_with"
twin "mock-team-lead [mock:team-read], the end" mock-team-lead "[$tl_h30]" 1 "$tl_with"
twin "mock-team-lead [mock:team-read], read_thread not offered" mock-team-lead "[$tl_system, $tl_read]" 1 "$fb_without"
twin "mock-team-lead [mock:team-summary], ask for the summary" mock-team-lead "[$tl_h30, $tl_sum_user]" "" "$tl_with"
twin "mock-team-lead [mock:team-summary], the summary" mock-team-lead "[$tl_sum_h, $(result tl-sum '{"summary":{"text":"Mock thread description."}}')]" 1 "$tl_with"

# `[mock:browse]`: the chat's model asking the browser agent (dev/browser-e2e.sh, ADR 0057). When the thread's tools offer `ask_agent` it asks
# `browser` once (`browse-ask-1`) to open the page the person named (a URL on `browser-site`), and to take a screenshot too when the person's
# message also says `[mock:shot]`; its last turn names what the page says (the lighthouse code and the count), taken from the result, so a result
# that did not go back to the model shows as "(not found)". Without `ask_agent` among its tools it says so. The persona rules stand aside.
br_system=$(system Chat 'I chat with you and answer your questions in plain words')
br_user=$(user '[mock:browse] What does http://browser-site:8080/ say? @browser please read it.')
br_shot_user=$(user '[mock:browse] [mock:shot] What does http://browser-site:8080/ say? @browser read it and show me.')
br_answer='I read the page at http://browser-site:8080/. Lighthouse code: PROBE-1. Ships counted in October: 7.'
br_t1=$(completion mock-persona "[$br_system, $br_user]" "$fb_with")
check "mock-persona [mock:browse]: the first turn asks the browser (ask_agent, browse-ask-1) to open the page the person named" \
  "$(printf '%s' "$br_t1" | jq -r '[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .agent, (.message | startswith("Open http://browser-site:8080/,")), (.message | contains("screenshot")))] | join(" | ")')" \
  "tool_calls | browse-ask-1 | ask_agent | browser | true | false"
check "mock-persona [mock:browse] [mock:shot]: the browser is asked for a screenshot too, and passed the marker its model answers on" \
  "$(completion mock-persona "[$br_system, $br_shot_user]" "$fb_with" | jq -r '.message.tool_calls[0].function.arguments | fromjson | [.agent, (.message | contains("Take a screenshot")), (.message | endswith("[mock:shot]"))] | join(" | ")')" \
  "browser | true | true"
check "mock-persona [mock:browse]: the browser's answer is in, the last turn names what the page says and its URL, from the result" \
  "$(completion mock-persona "[$br_system, $br_user, $(call browse-ask-1 ask_agent), $(result browse-ask-1 "$br_answer")]" "$fb_with" | jq -r '[.finish_reason, (.message.content | contains("Lighthouse code: PROBE-1") and contains("Ships counted in October: 7") and contains("Source: http://browser-site:8080/"))] | join(" | ")')" \
  "stop | true"
check "mock-persona [mock:browse]: an answer that is not in the history shows as (not found), never as an invented one" \
  "$(completion mock-persona "[$br_system, $br_user, $(call browse-ask-1 ask_agent), $(result browse-ask-1 'the page did not load')]" "$fb_with" | jq -r '.message.content | contains("Lighthouse code: (not found)")')" "true"
check "mock-persona [mock:browse]: with no ask_agent among the tools it says the browser was not asked, and calls nothing" \
  "$(completion mock-persona "[$br_system, $br_user]" "$fb_without" | jq -r '[.finish_reason, (.message.content | startswith("ask_agent was not offered")), (.message.tool_calls // [] | length)] | join(" | ")')" \
  "stop | true | 0"
twin "mock-persona [mock:browse], ask the browser" mock-persona "[$br_system, $br_user]" "" "$fb_with"
twin "mock-persona [mock:browse] [mock:shot], ask the browser for a screenshot too" mock-persona "[$br_system, $br_shot_user]" "" "$fb_with"
twin "mock-persona [mock:browse], name the answer" mock-persona "[$br_system, $br_user, $(call browse-ask-1 ask_agent), $(result browse-ask-1 "$br_answer")]" 2 "$fb_with"
twin "mock-persona [mock:browse], ask_agent not offered" mock-persona "[$br_system, $br_user]" 2 "$fb_without"

# `mock-browse`: the browser agent's own model (dev/agents/browser/agent, dev/browser-e2e.sh). A message that names a page starts a task: it resets the
# browser (`browser__browser_close`, browser-call-1), opens the page the message names (`browser__browser_navigate`, browser-call-2), reads it as
# Markdown (`browser__browser_markdown`, browser-call-3), takes a screenshot when the message says `[mock:shot]` (`browser__browser_screenshot`,
# browser-call-4), and answers with what the page says and its URL, taken from the results. A message that names no page is asked for one.
bm_system=$(jq -cn '{role: "system", content: "Your name is Browser.\nIn one sentence: I open public web pages for you and say what they show, with their links."}')
bm_user=$(user 'Open http://browser-site:8080/, read it and tell me what it says, with its URL.')
bm_shot_user=$(user 'Open http://browser-site:8080/, read it and tell me what it says, with its URL. Take a screenshot of it too. [mock:shot]')
bm_page='# Harbour Lighthouse Log

Lighthouse code: PROBE-2.

Ships counted in October: 9.'
bm_h1="$bm_system, $bm_user, $(call browser-call-1 browser__browser_close), $(result browser-call-1 'All browser tabs closed.')"
bm_h2="$bm_h1, $(call browser-call-2 browser__browser_navigate), $(result browser-call-2 'Navigated to http://browser-site:8080/')"
bm_h3="$bm_h2, $(call browser-call-3 browser__browser_markdown), $(result browser-call-3 "$bm_page")"
bm_s3="$bm_system, $bm_shot_user, $(call browser-call-1 browser__browser_close), $(result browser-call-1 x), $(call browser-call-2 browser__browser_navigate), $(result browser-call-2 x), $(call browser-call-3 browser__browser_markdown), $(result browser-call-3 "$bm_page")"
bm_shot='Shared browser_screenshot-0a1b2c3d.png (12.3 KiB, image/png). To show it in your answer, write ![description](browser_screenshot-0a1b2c3d.png).'
bm_s4="$bm_s3, $(call browser-call-4 browser__browser_screenshot), $(result browser-call-4 "$bm_shot")"
check "mock-browse: a message that names a page starts with a reset (browser__browser_close, browser-call-1)" \
  "$(completion mock-browse "[$bm_system, $bm_user]" | jq -r '[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, .message.tool_calls[0].function.arguments] | join(" | ")')" \
  "tool_calls | browser-call-1 | browser__browser_close | {}"
check "mock-browse: then it opens the page the message names (browser__browser_navigate, browser-call-2)" \
  "$(completion mock-browse "[$bm_h1]" | jq -r '[.message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .url)] | join(" | ")')" \
  "browser-call-2 | browser__browser_navigate | http://browser-site:8080/"
check "mock-browse: a page on another path of the site is the one it opens" \
  "$(completion mock-browse "[$bm_system, $(user 'Open http://browser-site:8080/notes.html please.'), $(call browser-call-1 browser__browser_close), $(result browser-call-1 x)]" | jq -r '.message.tool_calls[0].function.arguments | fromjson | .url')" \
  "http://browser-site:8080/notes.html"
check "mock-browse: then it reads the page as Markdown (browser__browser_markdown, browser-call-3)" \
  "$(completion mock-browse "[$bm_h2]" | jq -r '[.message.tool_calls[0].id, .message.tool_calls[0].function.name] | join(" | ")')" \
  "browser-call-3 | browser__browser_markdown"
check "mock-browse: then it answers with what the page says and its URL, from the result" \
  "$(completion mock-browse "[$bm_h3]" | jq -r '[.finish_reason, .message.content] | join(" | ")')" \
  "stop | I read the page at http://browser-site:8080/. Lighthouse code: PROBE-2. Ships counted in October: 9."
check "mock-browse [mock:shot]: once the page is read it takes a screenshot (browser__browser_screenshot, browser-call-4)" \
  "$(completion mock-browse "[$bm_s3]" | jq -r '[.message.tool_calls[0].id, .message.tool_calls[0].function.name] | join(" | ")')" \
  "browser-call-4 | browser__browser_screenshot"
check "mock-browse [mock:shot]: then it answers, and shows the screenshot by the file name the shared line gave (adam-rs ADR 0033)" \
  "$(completion mock-browse "[$bm_s4]" | jq -r '[.finish_reason, (.message.content | contains("Lighthouse code: PROBE-2") and contains("](browser_screenshot-0a1b2c3d.png)."))] | join(" | ")')" \
  "stop | true"
check "mock-browse [mock:shot]: a picture that was not shared (described only) is named as such, never as an invented file" \
  "$(completion mock-browse "[$bm_s3, $(call browser-call-4 browser__browser_screenshot), $(result browser-call-4 '[image not included: image/png]')]" | jq -r '.message.content | contains("](no-screenshot-was-shared.png)")')" "true"
check "mock-browse: a page that did not read shows as (not found), never as an invented one" \
  "$(completion mock-browse "[$bm_h2, $(call browser-call-3 browser__browser_markdown), $(result browser-call-3 'Error: Network error')]" | jq -r '.message.content | contains("Lighthouse code: (not found)")')" "true"
check "mock-browse: a message that names no page is asked for one, and nothing is called" \
  "$(completion mock-browse "[$bm_system, $(user hi)]" | jq -r '[.finish_reason, (.message.content | startswith("Give me the address of a public page")), (.message.tool_calls // [] | length)] | join(" | ")')" \
  "stop | true | 0"
twin "mock-browse, reset" mock-browse "[$bm_system, $bm_user]"
twin "mock-browse, open the page" mock-browse "[$bm_h1]"
twin "mock-browse, read it" mock-browse "[$bm_h2]"
twin "mock-browse, the answer" mock-browse "[$bm_h3]" 2
twin "mock-browse [mock:shot], the screenshot" mock-browse "[$bm_s3]"
twin "mock-browse [mock:shot], the answer" mock-browse "[$bm_s4]" 2
twin "mock-browse, no page" mock-browse "[$bm_system, $(user hi)]" 2

# `[mock:browse] [mock:browser-tool]`: the chat starting its own sub-agent `browser` (a remote one, `a2a:`, dev/compose.chat-browser.yaml, dev/chat-browser-e2e.sh;
# ADR 0057 amended 2026-10-09). Since adam-rs ADR 0089 slice C4 (6ebddc2, #600) no tool is named after a subagent: when the chat's tools offer
# `subagent_start` it calls it once (`browser-sub-1`, agent `browser`, `wait: true`) to open the page the person named and take a screenshot, passing
# `[mock:shot]` on; its last turn names what the page says, from the round's report, and names the screenshot the browser kept: a remote subagent's
# files are described in the report and never shared (adam-rs ADR 0089 C4), so the chat shows no picture.
bt_with='[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}},{"type":"function","function":{"name":"subagent_start","parameters":{"type":"object"}}}]'
bt_user=$(user '[mock:browse] [mock:browser-tool] [mock:shot] What does http://browser-site:8080/ look like? Ask the browser and show me.')
# shellcheck disable=SC2016 # the backticks are literal: adam's line for a file it did not include quotes the name
bt_result=$(printf 'session 01936f1c-7a2e-7000-8000-00000000004d (browser, "Read the page and take a screenshot"): round 1, closed\nreport: done\n     1\tI read the page at http://browser-site:8080/. Lighthouse code: PROBE-3. Ships counted in October: 11. I took a screenshot of it: ![The page, as the browser showed it](browser_screenshot-0a1b2c3d.png).\n     2\t[file `browser_screenshot-0a1b2c3d.png` not included: 12601 bytes, image/png]\n[end: 2 lines]')
bt_h1="$br_system, $bt_user, $(call browser-sub-1 subagent_start), $(result browser-sub-1 "$bt_result")"
check "mock-persona [mock:browser-tool]: the first turn starts the chat's own sub-agent browser (browser-sub-1) and waits, for the page the person named, with a screenshot" \
  "$(completion mock-persona "[$br_system, $bt_user]" "$bt_with" | jq -r '[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .agent, (.wait | tostring), (.prompt | startswith("Open http://browser-site:8080/,")), (.prompt | contains("Take a screenshot")), (.prompt | endswith("[mock:shot]")))] | join(" | ")')" \
  "tool_calls | browser-sub-1 | subagent_start | browser | true | true | true | true"
check "mock-persona [mock:browser-tool]: the browser's report is in, the last turn names the page's words and URL and the screenshot the browser kept, and shows no picture" \
  "$(completion mock-persona "[$bt_h1]" "$bt_with" | jq -r '[.finish_reason, (.message.content | contains("Lighthouse code: PROBE-3") and contains("Ships counted in October: 11") and contains("Source: http://browser-site:8080/") and contains("browser_screenshot-0a1b2c3d.png") and (contains("](") | not))] | join(" | ")')" \
  "stop | true"
check "mock-persona [mock:browser-tool]: a report that names no screenshot is said as such, never an invented file" \
  "$(completion mock-persona "[$br_system, $bt_user, $(call browser-sub-1 subagent_start), $(result browser-sub-1 'report: done. I read the page.')]" "$bt_with" | jq -r '.message.content | contains("(no screenshot named)")')" "true"
check "mock-persona [mock:browser-tool]: without subagent_start (the stack without the override) the browse script says ask_agent was not offered, and calls nothing" \
  "$(completion mock-persona "[$br_system, $bt_user]" "$fb_without" | jq -r '[.finish_reason, (.message.content | startswith("ask_agent was not offered")), (.message.tool_calls // [] | length)] | join(" | ")')" \
  "stop | true | 0"
twin "mock-persona [mock:browser-tool], start the sub-agent" mock-persona "[$br_system, $bt_user]" "" "$bt_with"
twin "mock-persona [mock:browser-tool], name the answer and the screenshot the browser kept" mock-persona "[$bt_h1]" 2 "$bt_with"

# `[mock:plan]`: the chat's model starting its `planner` helper, a sub-agent of its folder (dev/agents-e2e.sh, ADR 0050). Since adam-rs ADR 0089 slice C4 (6ebddc2,
# #600) no tool is named after a subagent: when the chat's tools offer `subagent_start` it calls it (`plan-call-1`, agent `planner`, `wait: true`) with a prompt
# that carries the marker of the helper's own run, `[mock:plan-sub]`; the helper's run (a request with that marker and no tool result last) is answered with a
# one-line plan; and the chat's last turn (the result of `plan-call-1` last, the round's report) shows the goal and the questions it takes from the result, and
# says it starts nothing before the person confirms. Without `subagent_start` among the tools it says so. The persona rules stand aside for both markers.
plan_system=$(system Chat 'I chat with you and answer your questions in plain words')
plan_user=$(user 'Help me organise a team offsite. [mock:plan]')
plan_with='[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}},{"type":"function","function":{"name":"subagent_start","parameters":{"type":"object"}}}]'
plan_without='[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}}]'
plan_message='[mock:plan-sub] The person wants to organise a team offsite for twelve people and has given no dates and no budget. Make the plan.'
plan_result=$(printf 'session 01936f1c-7a2e-7000-8000-00000000004c (planner, "Plan the team offsite"): round 1, closed\nreport: done\n     1\tGoal: Organise a team offsite for twelve people | Steps: 1) fix the dates | Questions: Which dates work and what is the budget?\n[end: 1 lines]')
plan_t1=$(completion mock-persona "[$plan_system, $plan_user]" "$plan_with")
check "mock-persona [mock:plan]: with subagent_start among the tools the chat starts the planner (plan-call-1), waits for it, with the helper's marker in its prompt" \
  "$(printf '%s' "$plan_t1" | jq -r '[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | [(keys | join(",")), .agent, (.wait | tostring), (.prompt | startswith("[mock:plan-sub]"))] | join(" "))] | join(" | ")')" \
  "tool_calls | plan-call-1 | subagent_start | agent,description,prompt,wait planner true true"
check "mock-persona [mock:plan]: the helper's own run (the marker, no tools) is answered with a plan that has a goal and questions" \
  "$(completion mock-persona "$(jq -cn --arg m "$plan_message" '[{role: "system", content: "You are the planner, a helper of the chat agent."}, {role: "user", content: $m}]')" | jq -r '[.finish_reason, (.message.content | startswith("Goal: ") and contains("Questions: "))] | join(" | ")')" \
  "stop | true"
plan_t3=$(completion mock-persona "[$plan_system, $plan_user, $(call plan-call-1 subagent_start), $(result plan-call-1 "$plan_result")]" "$plan_with")
check "mock-persona [mock:plan]: the plan is back: the chat shows its goal and its questions, from the result, and starts nothing before the person confirms" \
  "$(printf '%s' "$plan_t3" | jq -r '[.finish_reason, (.message.content | contains("Goal: Organise a team offsite for twelve people") and contains("Questions: Which dates work and what is the budget?") and contains("say go"))] | join(" | ")')" \
  "stop | true"
check "mock-persona [mock:plan]: a result that is not in the history shows as (missing), never as an invented plan" \
  "$(completion mock-persona "[$plan_system, $plan_user, $(call plan-call-1 subagent_start), $(result plan-call-1 'nothing useful')]" "$plan_with" | jq -r '.message.content | contains("Goal: (missing)")')" "true"
check "mock-persona [mock:plan]: with no subagent_start among the tools it says so, and calls nothing" \
  "$(completion mock-persona "[$plan_system, $plan_user]" "$plan_without" | jq -r '[.finish_reason, (.message.content | startswith("No session tools are offered")), (.message.tool_calls // [] | length)] | join(" | ")')" \
  "stop | true | 0"
twin "mock-persona [mock:plan], start the planner" mock-persona "[$plan_system, $plan_user]" "" "$plan_with"
twin "mock-persona [mock:plan], the planner's own run" mock-persona "$(jq -cn --arg m "$plan_message" '[{role: "system", content: "You are the planner, a helper of the chat agent."}, {role: "user", content: $m}]')" 2
twin "mock-persona [mock:plan], the plan is back" mock-persona "[$plan_system, $plan_user, $(call plan-call-1 subagent_start), $(result plan-call-1 "$plan_result")]" 2 "$plan_with"
twin "mock-persona [mock:plan], subagent_start not offered" mock-persona "[$plan_system, $plan_user]" 2 "$plan_without"

# `[mock:plan-session]`: the chat's planner as a session it keeps open (dev/agents-e2e.sh, adam-rs ADR 0045 slice 6). A folder that has
# `subagents/` is offered the session tools beside the synchronous ones, so a chat whose tools offer `subagent_start` starts its planner
# in a session it keeps open (`plan-session-start`, `keep_open: true`), with the marker of the session's first round in its prompt; the
# round's own run (that marker, no tool result last) answers with a plan; the chat's next turn (the start's result last, the report not
# yet read) says it waits; the turn adam makes once the round's report is read says the plan is ready and the session stays open; and the
# person's second round to the session (`[mock:plan-session-r2]`) is answered as round two. A body that ends with the person's message starts
# a session, whatever report its history holds, and one with no `subagent_start` among its tools is told that none was offered. The persona
# rules stand aside. The fallback stub is the least specific (priority 2, as plan.json's "planner is not offered"; its twin is 1), so the
# start's twin (0) still answers a streaming request that offers `subagent_start`.
# The report's text is shaped like adam's `read_output` (crates/adam-llm-agent/src/sessions.rs): a head line
# `session <id> (planner, "<description>"): round 1, <the session's state>` (`idle` for a session kept open: `state_word`), then
# `report: done`, then the round's answer as a page, then its `end_line`, so the script tells a read of a report from the start's result
# (JSON, no `report: `) by that line.
ps_system=$(system Chat 'I chat with you and answer your questions in plain words')
ps_user=$(user 'Organise a team offsite. [mock:plan-session]')
ps_with='[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}},{"type":"function","function":{"name":"subagent_start","parameters":{"type":"object"}}},{"type":"function","function":{"name":"planner","parameters":{"type":"object"}}}]'
ps_prompt='[mock:plan-session-r1] The person wants to organise a team offsite for twelve people and has given no dates and no budget. Make the plan.'
ps_plan='Goal: Organise a team offsite for twelve people | Steps: 1) fix the dates, 2) fix the budget, 3) book a venue | Questions: Which dates work and what is the budget?'
ps_started=$(result plan-session-start '{"session":"01936f1c-7a2e-7000-8000-00000000004b","agent":"planner","state":"working","keep_open":true}')
ps_report=$(result wait_1 "$(printf 'session 01936f1c-7a2e-7000-8000-00000000004b (planner, "Plan the team offsite"): round 1, idle\nreport: done\n1\t%s\n[end: 1 lines]\n' "$ps_plan")")
ps_t1=$(completion mock-persona "[$ps_system, $ps_user]" "$ps_with")
check "mock-persona [mock:plan-session]: with subagent_start among the tools the chat starts the planner in a session (plan-session-start)" \
  "$(printf '%s' "$ps_t1" | jq -r '[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name] | join(" | ")')" \
  "tool_calls | plan-session-start | subagent_start"
check "mock-persona [mock:plan-session]: the start keeps the session open, names the planner, and passes the marker of round 1 in its prompt" \
  "$(printf '%s' "$ps_t1" | jq -r '.message.tool_calls[0].function.arguments | fromjson | [(keys | join(",")), .agent, (.keep_open | tostring), (.prompt | startswith("[mock:plan-session-r1] "))] | join(" | ")')" \
  "agent,description,keep_open,prompt | planner | true | true"
check "mock-persona [mock:plan-session]: the round's own run is answered with a plan that has a goal and questions" \
  "$(completion mock-persona "$(jq -cn --arg m "$ps_prompt" '[{role: "system", content: "You are the planner, a helper of the chat agent."}, {role: "user", content: $m}]')" | jq -r '[.finish_reason, (.message.content | startswith("Goal: ") and contains("Questions: "))] | join(" | ")')" \
  "stop | true"
check "mock-persona [mock:plan-session]: the start's result is in and no report yet: the chat says it waits for the session" \
  "$(completion mock-persona "[$ps_system, $ps_user, $(call plan-session-start subagent_start), $ps_started]" "$ps_with" | jq -r '[.finish_reason, (.message.content | startswith("The planner is working in a session of its own"))] | join(" | ")')" \
  "stop | true"
check "mock-persona [mock:plan-session]: the report is read (a tool result last, its report: done line): the chat says the plan is ready and the session stays open" \
  "$(completion mock-persona "[$ps_system, $ps_user, $(call plan-session-start subagent_start), $ps_started, $(call wait_1 subagent_read), $ps_report]" "$ps_with" | jq -r '[.finish_reason, (.message.content | contains("its plan is ready") and contains("stays open"))] | join(" | ")')" \
  "stop | true"
check "mock-persona [mock:plan-session]: a report in the history and the person's message last: the chat starts the session, it never answers the report again" \
  "$(completion mock-persona "[$ps_system, $ps_user, $(call plan-session-start subagent_start), $ps_started, $(call wait_1 subagent_read), $ps_report, $(user 'and now?')]" "$ps_with" | jq -r '[.finish_reason, (.message.content // "none"), (.message.tool_calls[0].id)] | join(" | ")')" \
  "tool_calls | none | plan-session-start"
check "mock-persona [mock:plan-session]: the person's second round to the session is answered as round two" \
  "$(completion mock-persona "$(jq -cn --arg m "$ps_prompt" --arg p "$ps_plan" '[{role: "system", content: "You are the planner, a helper of the chat agent."}, {role: "user", content: $m}, {role: "assistant", content: $p}, {role: "user", content: "Book the venue. [mock:plan-session-r2]"}]')" | jq -r '[.finish_reason, (.message.content | startswith("Round two:"))] | join(" | ")')" \
  "stop | true"
check "mock-persona [mock:plan-session]: with no subagent_start among the tools the chat says it started no session, and calls nothing" \
  "$(completion mock-persona "[$ps_system, $ps_user]" "$plan_without" | jq -r '[.finish_reason, (.message.content | startswith("No session tools are offered")), (.message.tool_calls // [] | length)] | join(" | ")')" \
  "stop | true | 0"
twin "mock-persona [mock:plan-session], start the session" mock-persona "[$ps_system, $ps_user]" "" "$ps_with"
twin "mock-persona [mock:plan-session], the round's own run" mock-persona "$(jq -cn --arg m "$ps_prompt" '[{role: "system", content: "You are the planner, a helper of the chat agent."}, {role: "user", content: $m}]')" 2
twin "mock-persona [mock:plan-session], the chat waits" mock-persona "[$ps_system, $ps_user, $(call plan-session-start subagent_start), $ps_started]" 2 "$ps_with"
twin "mock-persona [mock:plan-session], the plan is ready" mock-persona "[$ps_system, $ps_user, $(call plan-session-start subagent_start), $ps_started, $(call wait_1 subagent_read), $ps_report]" 2 "$ps_with"
twin "mock-persona [mock:plan-session], round two" mock-persona "$(jq -cn --arg m "$ps_prompt" --arg p "$ps_plan" '[{role: "system", content: "You are the planner, a helper of the chat agent."}, {role: "user", content: $m}, {role: "assistant", content: $p}, {role: "user", content: "Book the venue. [mock:plan-session-r2]"}]')" 2
twin "mock-persona [mock:plan-session], a report in the history and a new message" mock-persona "[$ps_system, $ps_user, $(call plan-session-start subagent_start), $ps_started, $(call wait_1 subagent_read), $ps_report, $(user 'and now?')]" "" "$ps_with"
twin "mock-persona [mock:plan-session], subagent_start not offered" mock-persona "[$ps_system, $ps_user]" 2 "$plan_without"

check "an unknown model is a 404, not an invented answer" \
  "$(jq -cn '{model: "no-such-model", messages: [{role: "user", content: "hi"}]}' | curl -s -o /dev/null -w '%{http_code}' -X POST "$MODEL/v1/chat/completions" -H 'content-type: application/json' --data-binary @-)" "404"
check "the journal holds the requests, and exactly the unknown model was unmatched" \
  "$(curl -fsS "$MODEL/__admin/requests/unmatched" | jq -r '[(.requests | length), (.requests[0].body | fromjson | .model)] | join(" ")')" "1 no-such-model"
curl -sS -X DELETE "$MODEL/__admin/requests" -o /dev/null
# a utility call the gateway would refuse is not served by the stub either (these are unmatched requests, so they come after the check above)
check "mock-title: a call with no signed prompt is not served (the gateway refuses it, so the stub does)" \
  "$(jq -cn '{model: "mock-title", instructions: "x", input: "hello", max_output_tokens: 50, stream: false, store: false}' | curl -s -o /dev/null -w '%{http_code}' -X POST "$MODEL/v1/responses" -H 'content-type: application/json' --data-binary @-)" "404"
check "mock-title: a call with a key is not served either (the orchestrator holds none, ADR 0123)" \
  "$(jq -cn '{model: "mock-title", instructions: "x", input: "hello", max_output_tokens: 50, stream: false, store: false}' | curl -s -o /dev/null -w '%{http_code}' -X POST "$MODEL/v1/responses" -H 'content-type: application/json' -H 'Authorization: Bearer sk-not-held' -H 'Prompt-User-Signature: probe-envelope-0123456789' -H 'Prompt-Binding: probe-binding-0123456789' --data-binary @-)" "404"
curl -sS -X DELETE "$MODEL/__admin/requests" -o /dev/null

# --- the coder's model: the `[mock:share]` script (WireMock, dev/wiremock/coder-share) ----------------------------------------------
# The coder's model is `mock-coder` on `mock-openai`. Its scripts are adam-rs's, vendored (dev/coder/wiremock), and this one is ours,
# mounted beside them. The turn after the result of call N holds `sh-call-N` and not `sh-call-N+1`, so each turn is told by the ids the
# history holds, as the others are. From here on `completion`, `streamed` and `twin` talk to the coder's mock.
echo "== $CODER (the coder's model mock: the [mock:share] script)"
if [ -z "${3:-}" ] && ! curl -fsS --max-time 5 "$CODER/__admin/health" >/dev/null 2>&1; then
  echo "skip  the [mock:share] script: nothing answers at $CODER (and no CODER_MODEL_URL was given)"
else
  MODEL=$CODER
  check "coder model mock: health" "$(curl -sS -o /dev/null -w '%{http_code}' "$CODER/__admin/health")" "200"
  curl -sS -X DELETE "$CODER/__admin/requests" -o /dev/null

  # The coder's model speaks the Responses wire (adam-rs 0.24.0): a request is {model, instructions, input: [...]} and a turn's answer
  # is `.output[0]`, a `function_call` (call_id, name, arguments) or a `message` (content[0].text).
  ruser() { jq -cn --arg t "$1" '{type: "message", role: "user", content: $t}'; }
  rcall() { jq -cn --arg id "$1" --arg n "$2" '{type: "function_call", call_id: $id, name: $n, arguments: "{}"}'; }
  rresult() { jq -cn --arg id "$1" --arg o "$2" '{type: "function_call_output", call_id: $id, output: $o}'; }
  # rhistory PREFIX WORDS N: the input after the results of calls PREFIX-1..PREFIX-N.
  rhistory() {
    _h=$2
    _i=1
    while [ "$_i" -le "$3" ]; do
      _h="$_h, $(rcall "$1-$_i" some_tool), $(rresult "$1-$_i" ok)"
      _i=$((_i + 1))
    done
    printf '[%s]' "$_h"
  }
  rbody() { jq -cn --argjson input "$1" '{model: "mock-coder", instructions: "You are the coder.", input: $input}'; }
  rturn() { rbody "$1" | curl -sS -X POST "$CODER/v1/responses" -H 'content-type: application/json' --data-binary @- | jq -c '.output[0]'; }
  rstream() { rbody "$1" | jq -c '. + {stream: true}' | curl -sS -X POST "$CODER/v1/responses" -H 'content-type: application/json' --data-binary @-; }
  rcode() { curl -s -o /dev/null -w '%{http_code}' -X POST "$CODER/v1/responses" -H 'content-type: application/json' --data-binary "$1"; }
  tool_of() { jq -r '[.type, .call_id, .name] | join(" | ")'; }
  args_of() { jq -c '.arguments | fromjson'; }
  # rtwin LABEL INPUT: the stream's last event, `response.completed`, holds the same output as the plain answer.
  rtwin() {
    check "twin, $1: the stream completes with the plain answer" \
      "$(rstream "$2" | sed -n 's/^data: //p' | jq -sc '[.[] | select(.type == "response.completed")] | last | .response.output')" \
      "$(rbody "$2" | curl -sS -X POST "$CODER/v1/responses" -H 'content-type: application/json' --data-binary @- | jq -c '.output')"
  }

  share_user=$(ruser '[mock:share] make me a chart, a picture and a report, and show them')
  share_history() { rhistory sh-call "$share_user" "$1"; }
  turn() { rturn "$(share_history "$1")"; }

  t0=$(turn 0)
  check "mock-coder [mock:share]: the first turn starts a scratch project (sh-call-1)" "$(printf '%s' "$t0" | tool_of)" "function_call | sh-call-1 | start_scratch"
  t1=$(turn 1)
  check "mock-coder [mock:share]: then it writes chart.svg (sh-call-2)" "$(printf '%s' "$t1" | tool_of)" "function_call | sh-call-2 | write_file"
  printf '%s' "$t1" | args_of | jq -j '.content' > "$TMPB"
  check "mock-coder [mock:share]: chart.svg is the fixture file byte for byte (an SVG with a script and two handlers)" \
    "$(cmp -s "$TMPB" "$SHARE_FILES/chart.svg" && echo same || echo different) $(printf '%s' "$t1" | args_of | jq -r '.path')" "same chart.svg"
  t2=$(turn 2)
  check "mock-coder [mock:share]: then report.json (sh-call-3)" "$(printf '%s' "$t2" | tool_of)" "function_call | sh-call-3 | write_file"
  printf '%s' "$t2" | args_of | jq -j '.content' > "$TMPB"
  check "mock-coder [mock:share]: report.json is the fixture file byte for byte" \
    "$(cmp -s "$TMPB" "$SHARE_FILES/report.json" && echo same || echo different) $(printf '%s' "$t2" | args_of | jq -r '.path')" "same report.json"
  t3=$(turn 3)
  check "mock-coder [mock:share]: then it makes square.png with a command (run, sh-call-4)" "$(printf '%s' "$t3" | tool_of)" "function_call | sh-call-4 | run"
  printf '%s' "$t3" | args_of | jq -r '.command' | sed -n "s/^printf '%s' '\([A-Za-z0-9+\/=]*\)' | base64 -d > square.png\$/\1/p" | base64 -d > "$TMPB" 2>/dev/null || true
  check "mock-coder [mock:share]: the command decodes to the fixture PNG byte for byte" \
    "$(cmp -s "$TMPB" "$SHARE_FILES/square.png" && echo same || echo different)" "same"
  for spec in "4:sh-call-5:chart.svg:Chart" "5:sh-call-6:square.png:Square" "6:sh-call-7:report.json:Report"; do
    _t=${spec%%:*}
    _rest=${spec#*:}
    _id=${_rest%%:*}
    _rest=${_rest#*:}
    _path=${_rest%%:*}
    _name=${_rest#*:}
    check "mock-coder [mock:share]: it shares $_path as $_name ($_id)" \
      "$(turn "$_t" | jq -r '[.call_id, .name, (.arguments | fromjson | .path + " " + .name)] | join(" | ")')" \
      "$_id | share_file | $_path $_name"
  done
  check "mock-coder [mock:share]: then it reads which components the screen has (ui_catalog, sh-call-8)" "$(turn 7 | tool_of)" "function_call | sh-call-8 | ui_catalog"
  t8=$(turn 8)
  check "mock-coder [mock:share]: then it shows (sh-call-9): a Text and two Images" \
    "$(printf '%s' "$t8" | jq -r '[.type, .call_id, .name, (.arguments | fromjson | [.blocks[].component] | join("+"))] | join(" | ")')" \
    "function_call | sh-call-9 | show | Text+Image+Image"
  _svg_sha=$(sha256_stdin <"$SHARE_FILES/chart.svg")
  _png_sha=$(sha256_stdin <"$SHARE_FILES/square.png")
  check "mock-coder [mock:share]: the Images name the files by the SHA-256 of the fixtures (the SVG, then the PNG), each with an alt" \
    "$(printf '%s' "$t8" | args_of | jq -r '[.blocks[] | select(.component == "Image") | .artifact + ":" + ((.alt | length > 0) | tostring)] | join(" ")')" \
    "$_svg_sha:true $_png_sha:true"
  check "mock-coder [mock:share]: once show is answered it says what it made, in words" \
    "$(turn 9 | jq -r '[.type, (.content[0].text | contains("chart.svg") and contains("square.png") and contains("report.json") | tostring)] | join(" | ")')" \
    "message | true"
  check "mock-coder [mock:share]: a conversation without the keyword never gets this script (the vendored 404 stays for an off-script request)" \
    "$(rcode "$(rbody "[$(ruser 'something nobody scripted'), $(rcall sh-call-1 x), $(rresult sh-call-1 ok)]")")" "404"

  # The twins, as above: the stream completes with the plain answer, the arguments of a long call arrive in pieces.
  _t=0
  while [ "$_t" -le 9 ]; do
    rtwin "mock-coder [mock:share], turn $_t" "$(share_history "$_t")"
    _t=$((_t + 1))
  done
  check "twin, mock-coder [mock:share], show: the arguments of the call arrive in several deltas" \
    "$(rstream "$(share_history 8)" | grep -c '^event: response.function_call_arguments.delta' | awk '{print ($1 > 2) ? "true" : "false"}')" "true"
  # The `[mock:tier]` script (dev/wiremock/coder-tier, dev/tier-real-e2e.sh): start_scratch, write_file note.txt, an answer. The same whatever
  # the tier of the message: it is the coder, not the script, that refuses the write at `plan`.
  tier_user=$(ruser '[mock:tier] write note.txt')
  tier_history() { rhistory tier-call "$tier_user" "$1"; }
  tturn() { rturn "$(tier_history "$1")"; }
  check "mock-coder [mock:tier]: the first turn starts a scratch project (tier-call-1)" "$(tturn 0 | tool_of)" "function_call | tier-call-1 | start_scratch"
  check "mock-coder [mock:tier]: then it writes note.txt (tier-call-2)" \
    "$(tturn 1 | jq -r '[.type, .call_id, .name, (.arguments | fromjson | .path)] | join(" | ")')" \
    "function_call | tier-call-2 | write_file | note.txt"
  check "mock-coder [mock:tier]: then it answers in words, whatever the two results said" "$(tturn 2 | jq -r '[.type, (.content[0].text | length > 0 | tostring)] | join(" | ")')" "message | true"
  check "mock-coder [mock:tier]: a conversation without the keyword never gets this script" \
    "$(rcode "$(rbody "[$(ruser 'something nobody scripted'), $(rcall tier-call-1 x), $(rresult tier-call-1 ok)]")")" "404"
  _t=0
  while [ "$_t" -le 2 ]; do
    rtwin "mock-coder [mock:tier], turn $_t" "$(tier_history "$_t")"
    _t=$((_t + 1))
  done

  # The `[mock:upload]` script (dev/wiremock/coder-upload, cargo xtask ci upload-e2e): start_scratch, run (makes big.bin, 11 MiB), share_file, an answer.
  upload_user=$(ruser '[mock:upload] make an 11 MiB file and share it with me')
  upload_history() { rhistory uc-call "$upload_user" "$1"; }
  uturn() { rturn "$(upload_history "$1")"; }
  check "mock-coder [mock:upload]: the first turn starts a scratch project (uc-call-1)" "$(uturn 0 | tool_of)" "function_call | uc-call-1 | start_scratch"
  check "mock-coder [mock:upload]: then it makes big.bin with a command (run, uc-call-2)" "$(uturn 1 | tool_of)" "function_call | uc-call-2 | run"
  # The command writes the bytes the scenario computes the hash of: 11 MiB of 0xff.
  check "mock-coder [mock:upload]: the command is the one cargo xtask ci upload-e2e repeats (11534336 bytes of 0xff)" \
    "$(uturn 1 | jq -r '.arguments | fromjson | .command')" "head -c 11534336 /dev/zero | tr '\\0' '\\377' > big.bin"
  check "mock-coder [mock:upload]: then it shares big.bin as Big file (uc-call-3)" \
    "$(uturn 2 | jq -r '[.call_id, .name, (.arguments | fromjson | .path + " " + .name)] | join(" | ")')" \
    "uc-call-3 | share_file | big.bin Big file"
  check "mock-coder [mock:upload]: then it answers in words, naming the file" "$(uturn 3 | jq -r '[.type, (.content[0].text | contains("big.bin") | tostring)] | join(" | ")')" "message | true"
  check "mock-coder [mock:upload]: a conversation without the keyword never gets this script" \
    "$(rcode "$(rbody "[$(ruser 'something nobody scripted'), $(rcall uc-call-1 x), $(rresult uc-call-1 ok)]")")" "404"
  _t=0
  while [ "$_t" -le 3 ]; do
    rtwin "mock-coder [mock:upload], turn $_t" "$(upload_history "$_t")"
    _t=$((_t + 1))
  done

  # The `[mock:commands]` script (dev/wiremock/coder-commands, ours): one plain answer to a first turn, for dev/commands-e2e.sh.
  commands_user=$(ruser '/explain acme/app [mock:commands] nonce')
  check "mock-coder [mock:commands]: a first turn is answered in words and stops, no tool is called" \
    "$(rturn "[$commands_user]" | jq -r '[.type, (.content[0].text | startswith("Done:") | tostring)] | join(" | ")')" \
    "message | true"
  rtwin "mock-coder [mock:commands]" "[$commands_user]"
  check "the coder's mock matched every request of these checks" \
    "$(curl -fsS "$CODER/__admin/requests/unmatched" | jq -r '.requests | length')" "0"
  curl -sS -X DELETE "$CODER/__admin/requests" -o /dev/null
fi

[ "$fail" -eq 0 ] && echo "all checks passed"
exit "$fail"
