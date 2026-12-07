#!/usr/bin/env sh
# System-level test of the agents beside the coder (MVP slice 2): the stack lists three agents (Adam, the coder, `chat`, `researcher`), and each
# answers in its role on the mocks, through the orchestrator.
#
#   dev/agents-e2e.sh
#
# Start the `app` profile first (the coder image is about 2.9 GB, linux/amd64 only; `chat` and `researcher` run
# from the same image, with `adam-agent` and a folder each, so there is nothing more to pull):
#
#   docker compose --profile app up -d --build --wait
#
# The script speaks AG-UI, as the UI does (docs/api/agui.md), as CrateStack RPC (dev/lib/rpc.sh): one `runAgent` per thread, the
# thread's state from `getThread`, and the agent's words from the thread's frames (`connectThread`, mode run). The models are scripts on WireMock (dev/wiremock/model, the
# `mock-model` service): `mock-persona` greets from the first two lines of the agent's instructions, and
# `mock-researcher` calls `search__web_search` and names the first link of what comes back.
#
# It prints one ok or FAIL line per check and exits 1 if any failed:
#   * listAgents lists `adam chat researcher` first, in that order, and the card of each of the two new
#     agents was read (the orchestrator gives its description);
#   * CHAT, "hi": the thread ends `done` (a chat answers, it does not wait), the run stream ends with RUN_FINISHED,
#     the words say "I'm <name>" and the one-sentence summary of dev/agents/chat/agent, and do not ask for a
#     repository (the coder's greeting does); no artifact; `mock-model` saw a `mock-persona` request whose system
#     prompt is the folder's instructions and that offered no tool of the coder or of the search, and offered `turn_output`;
#   * RESEARCHER, "Who won the football world cup in 2014?": the thread ends `done`, the words cite a link of the
#     mock web search (https://example.org/mock-search/...), `mock-mcp-search` was called exactly once, with
#     `web_search` and a query that holds the person's words, and the model got the tool `search__web_search`
#     from the folder's mcp.json (and `turn_output`) and the results back (two requests: the call, then the answer); the call is one step
#     (`vymalo.step`, kind tool) labelled with the tool's title, `Web search` (adam-rs d56dd94: not `search__web_search`), whose start
#     carries the call's `input` (the query) and whose end carries its `output` (`{text}`, the mock's list of links), as the replay says it
#     (docs/api/steps-v1.md, "Input and output");
#   * CHAT, a plan (`[mock:plan]`, ADR 0050): the chat was offered its three helpers, the sub-agents of its folder (`researcher`,
#     `writer`, `planner`), through `subagent_start` and the prompt's *Child sessions* section that names them (adam-rs ADR 0089 slice C4,
#     adam-rs 6ebddc2, #600: no tool is named after a subagent); it starts `planner` with `wait: true`, which runs as a run of its own with
#     its own prompt; the call is one sub-agent step whose input names the planner; the plan comes back to the chat as the round's report,
#     and the chat shows its goal and its questions and asks the person to say go;
#   * CHAT, the planner as a kept-open session (`[mock:plan-session]`, adam-rs ADR 0045 slice 6, ADR 0072): the chat starts its planner
#     with `subagent_start` and `keep_open: true`, adam reads the round's report back into the chat's own turn (a `subagent_read` that
#     waits for the round, then the report), and the chat says the plan is ready and the session stays open; the session is ONE child
#     thread of the parent (not one per round), the person sends that thread a second round and the round-two script answers, the child's
#     log holds one user message (the person's) and two jobs (the round the agent started, then the person's), the person closes the
#     session (202, `childOf.state` `closed`, the parent's log `child_session_closed` once, a message to it then 409), and the AG-UI
#     stream has the session's card in the parent and `session-self` closed in the child;
#   * ADAM (the coder), "hi" (cheap, and the contrast): the thread ends `blocked` and the words say "I'm Adam" (its folder's name, vendored,
#     since adam-rs 4363924; the name the orchestrator lists is the agents file's, also Adam);
#   * `mock-model` matched every request.
# Exit status 0 when every check passed.
#
# Environment (defaults match compose.yaml on one machine):
#   BASE_URL              http://127.0.0.1:${EDGE_PORT:-8080}, the compose `edge`: oauth2-proxy in front of the API (ADR 0033)
#   AUTH_EMAIL            dev@example.com, the user: the token of dev/auth-header.sh is theirs
#   MOCK_MODEL_URL        http://127.0.0.1:${MOCK_MODEL_PORT:-8094}
#   MOCK_MCP_SEARCH_URL   http://127.0.0.1:${MOCK_MCP_SEARCH_PORT:-8096}
#   CHAT_AGENT_DIR        dev/agents/chat/agent             the folder the chat runs on; its name and summary are read from it
#   RESEARCHER_AGENT_DIR  dev/agents/researcher/agent       the same for the researcher
#   TIMEOUT               120    seconds to wait for a thread to stop
#
# It EMPTIES the request journal of `mock-model` and the call journal of `mock-mcp-search` first, so run it on a
# stack you are not in the middle of another scenario on.
# Needs curl and jq (and python3 for a v7 UUID; /proc or uuidgen, which make a v4, are the fallback). *Verified 2026-11-27* against the `app` profile on the pinned adam (`sha-9f90f1e`);
# CI runs it in `.github/workflows/coder-e2e.yml`.
set -eu

base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
email=${AUTH_EMAIL:-dev@example.com}
# The API wants a bearer token of the mock issuer, not a header (ADR 0033): dev/auth-header.sh prints the header line.
id_header=$(sh "$(dirname "$0")/auth-header.sh" "$email")
# shellcheck disable=SC1091
. "$(dirname "$0")/lib/rpc.sh"
model=${MOCK_MODEL_URL:-http://127.0.0.1:${MOCK_MODEL_PORT:-8094}}
model=${model%/}
search=${MOCK_MCP_SEARCH_URL:-http://127.0.0.1:${MOCK_MCP_SEARCH_PORT:-8096}}
search=${search%/}
timeout=${TIMEOUT:-120}

root=$(cd "$(dirname "$0")/.." && pwd)
chat_dir=${CHAT_AGENT_DIR:-$root/dev/agents/chat/agent}
researcher_dir=${RESEARCHER_AGENT_DIR:-$root/dev/agents/researcher/agent}

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
expect() { # expect DESCRIPTION ACTUAL EXPECTED
  if [ "$2" = "$3" ]; then ok "$1"; else bad "$1: expected '$3', got '$2'"; fi
}
finish() {
  if [ "$fail" -eq 0 ]; then echo "agents e2e passed"; else echo "agents e2e FAILED"; exit 1; fi
}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

api() { # api METHOD PATH: the body on stdout, non-zero when the status is not 2xx (a plain route: the export)
  curl --fail-with-body -sS --max-time 60 -X "$1" "$base$2" -H "$id_header"
}

uuid() { python3 -c 'import os,time;m=time.time_ns()//1000000;print("%08x-%04x-7%03x-%04x-%012x"%(m>>16,m&65535,int.from_bytes(os.urandom(2),"big")&4095,32768|int.from_bytes(os.urandom(2),"big")&16383,int.from_bytes(os.urandom(6),"big")))' 2>/dev/null || { echo 'uuid: python3 is missing, so this is a v4 id and recent will not be creation order' >&2; cat /proc/sys/kernel/random/uuid 2>/dev/null || uuidgen | tr 'A-F' 'a-f'; }; }

# persona DIR: sets name and summary from an agent folder: `display_name: <name>` under `vars` in the
# frontmatter, and the line `In one sentence: <summary>.` that opens the body. The mock ends the summary at its
# first period, so it holds none.
persona() {
  instructions=$1/instructions.md
  if [ ! -f "$instructions" ]; then
    echo "FAIL $instructions does not exist (the folder that holds instructions.md)"
    exit 1
  fi
  name=$(sed -n 's/^[[:space:]]*display_name:[[:space:]]*//p' "$instructions" | head -n 1)
  summary=$(sed -n 's/^In one sentence: \([^.]*\)\..*$/\1/p' "$instructions" | head -n 1)
  if [ -z "$name" ] || [ -z "$summary" ]; then
    echo "FAIL $instructions has no 'display_name:' var or no 'In one sentence: <summary>.' line"
    exit 1
  fi
}

# say AGENT TEXT: one thread for the agent whose first message is TEXT. Waits for the thread to stop and sets
#   state     the state the thread ended in
#   outcome   how the run stream ended (success, interrupt, error: <code>, or empty)
#   said      the words of every assistant message of the thread, joined
#   events    the file holding the thread's frames (a JSON array)
#   thread    the id of the thread it made (also left in `_thread`; a caller copies it at once, the next `say` overwrites it)
say() {
  _agent=$1
  _thread=$(uuid)
  thread=$_thread
  _input=$(jq -n --arg thread "$_thread" --arg run "$(uuid)" --arg msg "$(uuid)" --arg text "$2" '{
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [{id: $msg, role: "user", content: $text}], forwardedProps: {}}')
  echo "thread $_thread ($_agent): $2"
  _deadline=$(( $(date +%s) + timeout ))
  if ! rpc_frames -t "$timeout" runAgent agentId="$_agent" body:="$_input" >"$tmp/run.json" 2>"$tmp/err"; then
    bad "runAgent $_agent answered HTTP ${RPC_STATUS:-none}: $(head -c 300 "$tmp/err") $(head -c 300 "$tmp/run.json")"
    finish
  fi
  outcome=$(rpc_events_of "$tmp/run.json" | jq -rs '[.[] | select(.type == "RUN_FINISHED" or .type == "RUN_ERROR")] | last
    | if . == null then "" elif .type == "RUN_ERROR" then "error: \(.code // "")" else (.outcome.type // "success") end' 2>/dev/null || true)
  state=
  while :; do
    state=$(rpc getThread threadId="$_thread" 2>/dev/null | jq -r '.state // empty' || true)
    case $state in done | blocked | failed | cancelled) break ;; esac
    if [ "$(date +%s)" -ge "$_deadline" ]; then break; fi
    sleep 2
  done
  events=$tmp/events-$_agent.json
  rpc_events connectThread threadId="$_thread" mode=run 2>/dev/null | jq -s '.' > "$events" 2>/dev/null ||
    echo '[]' > "$events"
  # The words of every assistant message of the thread, in order.
  said=$(jq -r '[.[] | select(.type == "TEXT_MESSAGE_START" and .role == "assistant") | .messageId] as $ids
    | [.[] | select(.type == "TEXT_MESSAGE_CONTENT" and (.messageId | IN($ids[]))) | .delta] | join(" ")' "$events" 2>/dev/null || true)
  echo "the $_agent said: ${said:-<nothing>}"
}

# why EVENTS: what the thread said about a failure, to help whoever reads the log.
why() {
  jq -r '.[] | select(.type == "RUN_ERROR" or (.type == "ACTIVITY_SNAPSHOT" and (.activityType == "vymalo.status" or .activityType == "vymalo.error")))
         | "     \(.type) \(.activityType // "") \(.content.status // "") \(.content.message // .content.detail // .message // "")"' "$1" | head -n 20
}

# requests MOCK-MODEL-NAME: the bodies of the requests the model mock got for that model, as a JSON array, the
# oldest first (WireMock's journal lists the newest first).
requests() {
  curl -s --max-time 30 "$model/__admin/requests" |
    jq -c --arg m "$1" '[.requests | reverse | .[].request.body | fromjson? | select(.model == $m)]' 2>/dev/null || echo '[]'
}

# --- the agents ------------------------------------------------------------------------------------
if agents=$(rpc listAgents 2>"$tmp/err"); then
  ids=$(printf '%s' "$agents" | jq -r '[.[].id] | .[0:3] | join(" ")')
  if [ "$ids" = "adam chat researcher" ]; then
    ok "listAgents starts with adam chat researcher (Adam, the coder, is the default)"
  else
    bad "listAgents starts with '$ids', want 'adam chat researcher' (all: $(printf '%s' "$agents" | jq -c '[.[].id]'))"
    finish
  fi
  for a in chat researcher; do
    description=$(printf '%s' "$agents" | jq -r --arg a "$a" '.[] | select(.id == $a) | .description // empty')
    if [ -n "$description" ]; then
      ok "$a's card was read: \"$description\""
    else
      bad "$a has no description in listAgents: its card could not be read (is the $a service healthy? docker compose --profile app logs $a)"
    fi
  done
else
  bad "listAgents: $(head -c 300 "$tmp/err") $agents"
  finish
fi

# --- the journals start empty --------------------------------------------------------------------------
code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 30 -X DELETE "$model/__admin/requests" || true)
if [ "$code" = 200 ]; then ok "journal reset: $model"; else bad "journal reset: $model answered HTTP $code"; fi
code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 30 -X DELETE "$search/__journal" || true)
if [ "$code" = 200 ]; then ok "journal reset: $search"; else bad "journal reset: $search answered HTTP $code"; fi

# --- the chat ---------------------------------------------------------------------------------------
persona "$chat_dir"
echo "persona of $chat_dir: $name, \"$summary\""
chat_name=$name
chat_summary=$summary
say chat "hi"
if [ "$outcome" = success ]; then
  ok "chat: the run stream ended with RUN_FINISHED (success)"
else
  bad "chat: the run stream ended with '${outcome:-no terminal event}', want RUN_FINISHED (success)"
fi
if [ "$state" = "done" ]; then
  ok "chat: the thread ended done (a chat answers, it does not wait)"
else
  bad "chat: the thread ended '${state:-unknown}' (after at most ${timeout}s), want done"
  why "$events"
fi
case $said in
  *"I'm $chat_name"*) ok "chat: it says its name: I'm $chat_name" ;;
  *) bad "chat: the answer does not say \"I'm $chat_name\"" ;;
esac
case $said in
  *"$chat_summary"*) ok "chat: it says what it does: $chat_summary" ;;
  *) bad "chat: the answer does not say what it does (\"$chat_summary\")" ;;
esac
case $said in
  *[Rr]epositor*) bad "chat: the answer talks about a repository (that is the coder's greeting, not a chat's)" ;;
  *) ok "chat: no repository talk" ;;
esac
artifacts=$(jq -r '[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.artifact") | .content.name] | join(" ")' "$events" 2>/dev/null || true)
if [ -z "$artifacts" ]; then ok "chat: no tool ran: no artifact"; else bad "chat: a greeting produced artifacts: $artifacts"; fi
chat_requests=$(requests mock-persona)
first=$(printf '%s' "$chat_requests" | jq -r '.[0].messages[0].content // empty')
case $first in
  *"Your name is $chat_name."*"In one sentence: $chat_summary"*) ok "chat: the model's system prompt is the folder's instructions (its two persona lines)" ;;
  *) bad "chat: mock-model saw no mock-persona request whose system prompt holds \"Your name is $chat_name.\" and the one-sentence line (is the folder mounted at /etc/adam/agent the one in CHAT_AGENT_DIR?)" ;;
esac
# A chat has no tool of the coder and no search of its own: what a model is offered is what the folder and the binary give.
offered=$(printf '%s' "$chat_requests" | jq -r '[.[0].tools // [] | .[].function.name] | join(" ")')
case " $offered " in
  *" prepare_workspace "* | *" run_checks "* | *" commit_and_push "* | *" open_pull_request "* | *" search__web_search "*)
    bad "chat: the model was offered a tool the chat must not have: $offered" ;;
  *) ok "chat: the model was offered no code tool and no search (tools: ${offered:-none})" ;;
esac
# ...but it has three helpers, the sub-agents of its folder (agent/subagents/, ADR 0050). Since adam-rs ADR 0089 slice C4 (6ebddc2, #600) no
# tool is named after a subagent: the chat starts each with `subagent_start`, and the section *Child sessions* that adam appends to its
# prompt names the helpers it may start, each in backticks.
case " $offered " in
  *" subagent_start "*) ok "chat: the model was offered subagent_start, which starts its helpers" ;;
  *) bad "chat: the model was not offered subagent_start (tools: ${offered:-none}; is the folder's subagents/ mounted and valid?)" ;;
esac
helpers_line=$(printf '%s' "$first" | grep -m1 'The helpers you can start a session on:' || true)
for helper in researcher writer planner; do
  case $helpers_line in
    *"\`$helper\`"*) ok "chat: the model was offered its helper $helper (the prompt's Child sessions section names it)" ;;
    *) bad "chat: the model was not offered its helper $helper (helpers line: '${helpers_line:-none}'; is the folder's subagents/ mounted and valid?)" ;;
  esac
done
# The thread's own tool: the orchestrator lists `turn_output` in the grant of every message and adam-agent offers it to the model, whose
# instructions say to call it with the complete answer (adam-rs c0f12dd). The mock model does not call it: its reply is the answer.
case " $offered " in
  *" turn_output "*) ok "chat: the model was offered turn_output, the thread's tool for the answer" ;;
  *) bad "chat: the model was not offered turn_output (tools: ${offered:-none}; did the grant of the thread's tools reach the chat?)" ;;
esac

# --- the researcher -----------------------------------------------------------------------------------
persona "$researcher_dir"
researcher_name=$name
say researcher "Who won the football world cup in 2014?"
if [ "$outcome" = success ]; then
  ok "researcher: the run stream ended with RUN_FINISHED (success)"
else
  bad "researcher: the run stream ended with '${outcome:-no terminal event}', want RUN_FINISHED (success)"
fi
if [ "$state" = "done" ]; then
  ok "researcher: the thread ended done"
else
  bad "researcher: the thread ended '${state:-unknown}' (after at most ${timeout}s), want done"
  why "$events"
fi
case $said in
  *"https://example.org/mock-search/"*) ok "researcher: the answer cites a source of the mock web search" ;;
  *) bad "researcher: the answer cites no link of https://example.org/mock-search/" ;;
esac
calls=$(curl -s --max-time 30 "$search/__journal" || true)
count=$(printf '%s' "$calls" | jq -r '.calls | length' 2>/dev/null || echo '?')
if [ "$count" = 1 ]; then
  ok "researcher: mock-mcp-search got exactly one call"
else
  bad "researcher: mock-mcp-search got $count calls, want exactly one ($(printf '%s' "$calls" | jq -c '.calls' 2>/dev/null || echo "$calls"))"
fi
tool=$(printf '%s' "$calls" | jq -r '.calls[0].tool // empty' 2>/dev/null || true)
query=$(printf '%s' "$calls" | jq -r '.calls[0].arguments.query // empty' 2>/dev/null || true)
if [ "$tool" = web_search ] && [ -n "$query" ]; then
  ok "researcher: the call was web_search with the query \"$query\""
else
  bad "researcher: the call was '${tool:-none}' with the query '${query:-}', want web_search and a non-empty query"
fi
case $query in
  *football*) ok "researcher: the query holds the person's words" ;;
  *) bad "researcher: the query \"$query\" does not hold the person's words (football)" ;;
esac
researcher_requests=$(requests mock-researcher)
turns=$(printf '%s' "$researcher_requests" | jq -r 'length')
if [ "$turns" = 2 ]; then
  ok "researcher: two model requests, the call and then the answer"
else
  bad "researcher: $turns model requests, want 2 (the tool call, then the answer)"
fi
offered=$(printf '%s' "$researcher_requests" | jq -r '[.[0].tools // [] | .[].function.name] | join(" ")')
case " $offered " in
  *" search__web_search "*) ok "researcher: the model was offered search__web_search, the tool of its mcp.json (tools: $offered)" ;;
  *) bad "researcher: the model was offered '${offered:-no tool}', want search__web_search (is mock-mcp-search up, and MCP_ALLOW_INSECURE set?)" ;;
esac
case " $offered " in
  *" turn_output "*) ok "researcher: the model was offered turn_output, the thread's tool for the answer" ;;
  *) bad "researcher: the model was not offered turn_output (tools: ${offered:-none})" ;;
esac
first=$(printf '%s' "$researcher_requests" | jq -r '.[0].messages[0].content // empty')
case $first in
  *"Your name is $researcher_name."*) ok "researcher: the model's system prompt is the folder's instructions" ;;
  *) bad "researcher: the system prompt does not hold \"Your name is $researcher_name.\" (is the folder mounted at /etc/adam/agent the one in RESEARCHER_AGENT_DIR?)" ;;
esac
result=$(printf '%s' "$researcher_requests" | jq -r '[.[1].messages // [] | .[] | select(.role == "tool") | .content] | last // empty')
case $result in
  *"https://example.org/mock-search/"*) ok "researcher: the results of the search went back to the model" ;;
  *) bad "researcher: the second model request holds no search result (tool message: '${result:-none}')" ;;
esac

# The call as a step (steps/v1, adam-rs d56dd94: a tool step carries its input and its output, and an MCP tool's `title` is its label). The
# replay holds one `vymalo.step` snapshot per report of the step, the start first and the end last, and the end says the step as it stands.
# The mock search server gives `Web search` as the title of its one tool (dev/mock-mcp-search/server.mjs), so that is the label; without a
# title it would be `search__web_search`, as the model knows the tool.
# shellcheck disable=SC2016 # jq's own variables, not the shell's
steps_def='def steps: .[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.step"); '
search_steps=$(jq -c "$steps_def"'[steps | select(.content.kind == "tool" and .content.label == "Web search")]' "$events" 2>/dev/null || echo '[]')
n_search=$(printf '%s' "$search_steps" | jq -r 'map(.content.id) | unique | length' 2>/dev/null || echo 0)
if [ "$n_search" = 1 ]; then
  ok "researcher: the call is one step, labelled with the tool's title: Web search"
else
  seen=$(jq -r "$steps_def"'[steps | select(.content.kind == "tool") | .content.label] | unique | join(" ")' "$events" 2>/dev/null || true)
  bad "researcher: $n_search tool steps labelled 'Web search', want exactly one (tool steps seen: ${seen:-none}; is the label the MCP tool's title?)"
fi
step_state=$(printf '%s' "$search_steps" | jq -r 'last | .content.state // empty' 2>/dev/null || true)
if [ "$step_state" = completed ]; then
  ok "researcher: the step ended completed"
else
  bad "researcher: the Web search step ended '${step_state:-none}', want completed"
fi
step_query=$(printf '%s' "$search_steps" | jq -r 'first | .content.input.query // empty' 2>/dev/null || true)
case $step_query in
  *football*) ok "researcher: the step's start carries the call's input, the query \"$step_query\"" ;;
  *) bad "researcher: the step's start carries no input with the person's words (input.query: '${step_query:-none}'; steps/v1 input, adam-rs d56dd94)" ;;
esac
step_output=$(printf '%s' "$search_steps" | jq -r 'last | .content.output.text // empty' 2>/dev/null || true)
step_error=$(printf '%s' "$search_steps" | jq -r 'last | .content.output.error // false' 2>/dev/null || true)
case $step_output in
  *"https://example.org/mock-search/"*)
    if [ "$step_error" = false ]; then
      ok "researcher: the step's end carries the output, the links of the mock web search (not an error)"
    else
      bad "researcher: the step's output is marked as an error: $step_output"
    fi ;;
  *) bad "researcher: the step's end carries no output with a link of the mock web search (output.text: '${step_output:-none}'; steps/v1 output, adam-rs d56dd94)" ;;
esac

# --- the chat's helpers: a plan (ADR 0050) -----------------------------------------------------------------------------
# A sub-agent is started by the chat: the script `[mock:plan]` of `mock-persona` calls `subagent_start` (agent `planner`, `wait: true`, adam-rs
# ADR 0089 slice C4) with a prompt that holds the marker of the helper's own run, the helper's run is answered with a one-line plan, its
# report is the call's result, and the chat shows its goal and its questions and waits for the person.
say chat "Help me organise a team offsite. [mock:plan]"
if [ "$outcome" = success ]; then
  ok "chat, planner: the run stream ended with RUN_FINISHED (success)"
else
  bad "chat, planner: the run stream ended with '${outcome:-no terminal event}', want RUN_FINISHED (success)"
fi
if [ "$state" = "done" ]; then
  ok "chat, planner: the thread ended done"
else
  bad "chat, planner: the thread ended '${state:-unknown}', want done"
  why "$events"
fi
case $said in
  *"Goal: Organise a team offsite for twelve people"*"Questions: Which dates work and what is the budget?"*"say go"*)
    ok "chat, planner: the answer shows the helper's goal and questions and waits for the person" ;;
  *) bad "chat, planner: the answer does not show the planner's goal and questions and ask the person to say go" ;;
esac
planner_steps=$(jq -r "$steps_def"'[steps | select(.content.kind == "subagent" and ((.content.label // "") + " " + (.content.id // "") + " " + (.content.input.agent // "") | test("planner"; "i"))) | .content.id] | unique | length' "$events" 2>/dev/null || echo 0)
if [ "${planner_steps:-0}" = 1 ]; then
  ok "chat, planner: the call of the helper is one sub-agent step"
else
  seen=$(jq -r "$steps_def"'[steps | "\(.content.kind):\(.content.label)"] | unique | join(" | ")' "$events" 2>/dev/null || true)
  bad "chat, planner: ${planner_steps:-0} sub-agent steps name the planner, want one (steps seen: ${seen:-none})"
fi
plan_requests=$(requests mock-persona)
plan_child=$(printf '%s' "$plan_requests" | jq -r '[.[] | select(.messages[0].content // "" | startswith("You are the planner")) | .messages[-1].content] | first // empty')
case $plan_child in
  "[mock:plan-sub] "*) ok "chat, planner: the helper ran as a run of its own, with its own prompt and the chat's message" ;;
  *) bad "chat, planner: no model request had the planner's system prompt and the chat's message last (seen: '${plan_child:-none}')" ;;
esac
plan_final=$(printf '%s' "$plan_requests" | jq -r '[.[] | select(.messages[0].content // "" | startswith("Your name is")) | select(.messages[-1].role == "tool") | .messages[-1].content] | last // empty')
# The result of `subagent_start` with `wait` is the round's report: a header line naming the session and the helper, `report: done`, then
# the helper's answer, numbered by lines (adam-rs ADR 0089).
case $plan_final in
  *"(planner, "*"report: done"*"Goal: "*) ok "chat, planner: the helper's result went back to the chat's model, as the round's report" ;;
  *) bad "chat, planner: the chat's last request holds no tool result with the plan (tool message: '${plan_final:-none}')" ;;
esac

# --- the chat's planner as a kept-open session (adam-rs ADR 0045 slice 6, ADR 0072) -----------------------------------------
# A folder with `subagents/` is offered the session tools beside the synchronous ones, so the chat starts its planner with
# `subagent_start` and `keep_open: true`: the round runs as a job of a child thread of its own, adam reads the round's report back into
# the chat's turn (a `subagent_read` with `wait: true` at the end of the turn, then the report), and the chat answers once it has it.
# The script `[mock:plan-session]` says all of that (dev/check-agent-mocks.sh plays it turn by turn); here the real adam decides. The
# session is ONE child thread of the parent, however many rounds it has: a round is a job of that thread, never a thread of its own.
echo "== the chat's planner as a kept-open session"
say chat "Organise a team offsite. [mock:plan-session]"
ps_parent=$thread
if [ "$outcome" = success ]; then
  ok "chat, plan session: the run stream ended with RUN_FINISHED (success)"
else
  bad "chat, plan session: the run stream ended with '${outcome:-no terminal event}', want RUN_FINISHED (success)"
fi
if [ "$state" = "done" ]; then
  ok "chat, plan session: the thread ended done"
else
  bad "chat, plan session: the thread ended '${state:-unknown}', want done"
  why "$events"
fi
case $said in
  *"its plan is ready"*) ok "chat, plan session: the answer says the plan is ready, the words of the turn the round's report reached" ;;
  *) bad "chat, plan session: the answer does not say the plan is ready (said: ${said:-<nothing>})" ;;
esac
case $said in
  *"stays open"*) ok "chat, plan session: the answer says the session stays open, so the person may send it more" ;;
  *) bad "chat, plan session: the answer does not say the session stays open" ;;
esac

# post PROCEDURE ARGS...: the HTTP status on stdout, the body in $tmp/post.json. A success is 200 whatever the old route answered
# (the close was a 202).
post() {
  RPC_BODY=$tmp/post.json rpc_http "$@"
}
problem_code() { rpc_error_code "$1"; }

# run_props THREAD TEXT PROPS OUT: one run of the chat (the child thread's agent) on the thread, to its end. `200` on stdout when the
# stream opened, `refused` when it did not (a stream refused before it opens has no HTTP status of its own: the error is its one item,
# so the 409 of the old route is the code now); the frames, or the refusal, in OUT.
run_props() {
  _input=$(jq -n --arg thread "$1" --arg run "$(uuid)" --arg msg "$(uuid)" --arg text "$2" --argjson props "$3" '{
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [{id: $msg, role: "user", content: $text}], forwardedProps: $props}')
  if rpc_frames -t "$timeout" runAgent agentId=chat body:="$_input" >"$4" 2>"$tmp/err"; then echo 200; else echo refused; fi
}

# export_of THREAD FILE: the thread's log in FILE.
export_of() { api GET "/api/threads/$1/export" >"$2" 2>/dev/null || echo '{"events":[]}' >"$2"; }

# wait_for_events THREAD KIND COUNT FILE: waits (up to TIMEOUT seconds) until the thread's log holds COUNT events of KIND; the log is in FILE.
wait_for_events() {
  _deadline=$(( $(date +%s) + timeout ))
  while :; do
    export_of "$1" "$4"
    _n=$(jq -r --arg k "$2" '[.events[] | select(.kind == $k)] | length' "$4" 2>/dev/null || echo 0)
    if [ "$_n" -ge "$3" ] || [ "$(date +%s)" -ge "$_deadline" ]; then break; fi
    sleep 1
  done
}

# wait_state THREAD: waits (up to TIMEOUT seconds) until the thread stops, and prints the state it ended in (or the last one it saw).
wait_state() {
  _deadline=$(( $(date +%s) + timeout ))
  _state=
  while :; do
    _state=$(rpc getThread threadId="$1" 2>/dev/null | jq -r '.state // empty' || true)
    case $_state in done | blocked | failed | cancelled) echo "$_state"; return 0 ;; esac
    if [ "$(date +%s)" -ge "$_deadline" ]; then echo "${_state:-unknown}"; return 0; fi
    sleep 1
  done
}

# wait_child_state THREAD STATE: waits until the thread's childOf.state is STATE; prints the last one it saw.
wait_child_state() {
  _deadline=$(( $(date +%s) + timeout ))
  while :; do
    _cs=$(rpc getThread threadId="$1" 2>/dev/null | jq -r '.childOf.state // empty' || true)
    if [ "$_cs" = "$2" ] || [ "$(date +%s)" -ge "$_deadline" ]; then echo "$_cs"; return 0; fi
    sleep 1
  done
}

# frames THREAD FILE: the thread's AG-UI events, replayed from the start, as one JSON array in FILE.
frames() {
  rpc_events connectThread threadId="$1" mode=run 2>/dev/null | jq -s '.' >"$2" 2>/dev/null || echo '[]' >"$2"
}

# rail_children: how many threads of the person's list are children of the parent (`childOf.threadId`); the list is shared with every
# other thread of the person, so ask for a page large enough for it (dev/rail-e2e.sh, dev/delete-e2e.sh).
rail_children() {
  rpc listThreads order=rail limit:=100 2>/dev/null | jq -r --arg p "$ps_parent" '[.[] | select(.childOf.threadId == $p)] | length' 2>/dev/null || echo "?"
}

wait_for_events "$ps_parent" child_session_reported 1 "$tmp/ps-parent.export.json"
ps_child=$(jq -r '[.events[] | select(.kind == "child_session_opened") | .data.thread] | first // ""' "$tmp/ps-parent.export.json")
ps_session=$(jq -r '[.events[] | select(.kind == "child_session_opened") | .data.session] | first // ""' "$tmp/ps-parent.export.json")
if [ -n "$ps_child" ]; then ok "chat, plan session: the parent names the child thread of the session"; else bad "chat, plan session: the parent names no child thread ($(jq -c '[.events[] | select(.kind | test("child_session"))]' "$tmp/ps-parent.export.json"))"; fi
# Without a child thread every check below would fail on an empty id, after a minute of waits: stop here, with the one failure that says why.
[ -n "$ps_child" ] || finish
expect "chat, plan session: the parent's log opened the session once, the helper planner, kept open, round 1" \
  "$(jq -r '[.events[] | select(.kind == "child_session_opened")] | "\(length) \(.[0].data.agent) \(.[0].data.keepOpen) \(.[0].data.round)"' "$tmp/ps-parent.export.json")" \
  "1 planner true 1"
# The positive case is not asserted here: a session the orchestrator first learns from the parent task's sessions object legitimately has
# no `by` (only the events carry it), so this scenario cannot tell `by: agent` from absent — a regression that drops `by` on the wire is
# invisible to `dev/`. What it can say is that nobody claims the person started it.
expect "chat, plan session: no child_session_opened says the person started it (the chat's model did)" \
  "$(jq -r '[.events[] | select(.kind == "child_session_opened" and .data.by == "person")] | length' "$tmp/ps-parent.export.json")" "0"
# The round is a job of the child thread, never of the parent: the parent's log has no job of its own here, and its conversation carries
# the report instead (adam appends the read to the chat's turn).
expect "chat, plan session: the parent's own log holds no job_started (the round ran in the child and the report came into the chat's turn)" \
  "$(jq -r '[.events[] | select(.kind == "job_started")] | length' "$tmp/ps-parent.export.json")" "0"
expect "chat, plan session: the first report the parent's log holds is round 1, done" \
  "$(jq -r '[.events[] | select(.kind == "child_session_reported")] | first | "\(.data.round) \(.data.report)"' "$tmp/ps-parent.export.json")" "1 done"
# The prompt of the session's first round is not a turn of the parent (child-sessions-v1.md, section 4): it is in no message of the
# parent's conversation (the `agent_step` start of `subagent_start` carries it as the call's input, steps/v1, as for any tool step).
expect "chat, plan session: the session's first prompt is in no message of the parent's conversation" \
  "$(jq -r '[.events[] | select(.kind == "user_message" or .kind == "agent_message") | tostring] | join(" ") | contains("[mock:plan-session-r1]")' "$tmp/ps-parent.export.json")" "false"
expect "chat, plan session: the person's list has exactly one child of the parent after round 1" "$(rail_children)" "1"

# --- the person sends the kept-open session a second round, then closes it ------------------------------------------------
expect "chat, plan session: the person's message to the child thread (round 2) answers 200" \
  "$(run_props "$ps_child" "Book the venue. [mock:plan-session-r2]" '{}' "$tmp/ps-round2.json")" "200"
# Round 2 first: the child is `done` as soon as round 1 ends, so the state alone would pass before the person's round exists.
wait_for_events "$ps_child" job_started 2 "$tmp/ps-child.export.json"
expect "chat, plan session: the child thread ends done again (round 2 ended)" "$(wait_state "$ps_child")" "done"
# ADR 0072 decision 3: the round the agent starts is an observed job of the child thread and carries its round; a round the person
# starts in the child thread is an ordinary job of it, so its `job_started` carries none (the parent's log is where its report lands).
expect "chat, plan session: the child's log holds two jobs, the first the round the agent started (job 1, round 1, by the agent)" \
  "$(jq -r '[.events[] | select(.kind == "job_started") | "\(.data.job):\(.data.round.number // "-"):\(.data.round.by // "-")"] | join(",")' "$tmp/ps-child.export.json")" \
  "1:1:agent,2:-:-"
expect "chat, plan session: the child's log holds exactly one user message, the person's round-2 text" \
  "$(jq -r '[.events[] | select(.kind == "user_message")] | "\(length) \(.[0].data.text // "")"' "$tmp/ps-child.export.json")" \
  "1 Book the venue. [mock:plan-session-r2]"
expect "chat, plan session: the round-two script's words are the child's answer, and the first round's prompt is nowhere in its log" \
  "$(jq -r '[(tostring | contains("[mock:plan-session-r1]")), ([.events[] | select(.kind == "agent_message") | .data.text // "" | select(contains("Round two:"))] | length)] | join(" ")' "$tmp/ps-child.export.json")" \
  "false 1"
expect "chat, plan session: the parent's log holds the report of round 2 too, once it ended" \
  "$(export_of "$ps_parent" "$tmp/ps-parent.export.json"; jq -r '[.events[] | select(.kind == "child_session_reported") | "\(.data.round):\(.data.report)"] | join(",")' "$tmp/ps-parent.export.json")" \
  "1:done,2:done"
expect "chat, plan session: the person's list still has exactly one child of the parent, not one per round" "$(rail_children)" "1"

expect "chat, plan session: closeChildSession answers 200 (the route answered 202)" \
  "$(post closeChildSession threadId="$ps_child" body:='{"cancel":false}')" "200"
expect "chat, plan session: the session ends closed" "$(wait_child_state "$ps_child" closed)" "closed"
expect "chat, plan session: a message to the closed session is refused, session_closed" \
  "$(run_props "$ps_child" "Anything else?" '{}' "$tmp/ps-closed.json") $(problem_code "$tmp/ps-closed.json")" "refused session_closed"
# The child's state and the parent's event are two commits, the child's first: wait for the event (this writes the export) rather than
# reading it once, or the assertion races the second commit.
wait_for_events "$ps_parent" child_session_closed 1 "$tmp/ps-parent.export.json"
expect "chat, plan session: the parent's log holds child_session_closed once, naming that child thread and session" \
  "$(jq -r --arg c "$ps_child" --arg s "$ps_session" '[.events[] | select(.kind == "child_session_closed" and .data.thread == $c and .data.session == $s)] | length' "$tmp/ps-parent.export.json")" \
  "1"
rpc getThread threadId="$ps_child" >"$tmp/ps-child.json" 2>/dev/null || echo '{}' >"$tmp/ps-child.json"
expect "chat, plan session: childOf says the helper planner, kept open, closed, nested under the parent" \
  "$(jq -r '.childOf | "\(.agent) \(.keepOpen) \(.state)"' "$tmp/ps-child.json") $(jq -r '.nestedUnder' "$tmp/ps-child.json")" \
  "planner true closed $ps_parent"
expect "chat, plan session: the person's list still has exactly one child of the parent after the close" "$(rail_children)" "1"

frames "$ps_parent" "$tmp/ps-parent.frames.json"
expect "chat, plan session: the parent's stream has a vymalo.session card of that session, naming the child thread and the helper planner" \
  "$(jq -r --arg c "$ps_child" --arg s "$ps_session" '[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.session" and .content.threadId == $c and .content.session == $s) | .content.agent] | unique | join(",")' "$tmp/ps-parent.frames.json")" \
  "planner"
frames "$ps_child" "$tmp/ps-child.frames.json"
expect "chat, plan session: the child's own card (session-self) ends closed, close asked, kept open" \
  "$(jq -r '[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .messageId == "session-self")] | last | .content | "\(.state) \(.closeAsked) \(.keepOpen) \(.agent)"' "$tmp/ps-child.frames.json")" \
  "closed true true planner"

# --- Adam, the coder, for contrast ---------------------------------------------------------------------
say adam "hi"
if [ "$state" = blocked ]; then
  ok "adam: the thread ended blocked (it asks what it can help with, where the chat answered)"
else
  bad "adam: the thread ended '${state:-unknown}', want blocked"
  why "$events"
fi
case $said in
  # The name the agent SAYS is its folder's (dev/coder/agent, vendored): "Adam" since adam-rs's own rename (adam-rs ADR 0021, 4363924) is in
  # the pin; the name the orchestrator LISTS is the agents file's, also Adam.
  *"I'm Adam"*) ok "adam: it says its name, the one of its folder: I'm Adam" ;;
  *) bad "adam: the answer does not say \"I'm Adam\" (the name in the vendored folder)" ;;
esac

# --- nothing off-script ------------------------------------------------------------------------------
unmatched=$(curl -s --max-time 30 "$model/__admin/requests/unmatched" | jq -r '.requests | length' 2>/dev/null || echo '?')
if [ "$unmatched" = 0 ]; then
  ok "mock-model matched every request"
else
  bad "mock-model saw $unmatched unmatched requests (see $model/__admin/requests/unmatched)"
fi

finish
