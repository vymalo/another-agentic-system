#!/usr/bin/env sh
# System-level test of a file handed from an agent to a person (ADR 0032, plan 10 section 3.3): the coder makes three files in a
# scratch project, shares each with `share_file` (an A2A artifact with a `raw` part), the orchestrator keeps them in its artifact
# store and the thread's log holds only references, the coder then places two of them in a surface with the catalog's `Image`, and
# the API serves the bytes to the thread's owner and to nobody else.
#
#   dev/artifact-e2e.sh
#
# Start the `app` profile first (the coder image is about 2.9 GB, linux/amd64 only):
#
#   docker compose --profile app up -d --build --wait
#
# Why the coder, and why its own entry. `share_file` is a tool of adam-coder (adam-rs ADR 0012: it reads one file of the coder's
# workspace and returns it as a file artifact); the agents that are only a folder (`chat`, `researcher`, served by adam-agent) have no
# workspace and no such tool, and an agent that is not adam would need a script of its own on a WireMock A2A mock that cannot make
# bytes. The coder's gate (`coder` in dev/agents.yaml) wants the checks of a pushed commit and a green CI report, and this task
# pushes nothing (the person asked for a result, not for a change to a repository), so it runs as `coder-share`: the same coder, no
# gate. (Since ADR 0018's status note of 2026-10-04 the gate verifies only pushed work, so on `coder` this job would be an answer and
# end done as well; `coder-share` stays so that this scenario is unchanged.) Its model is `mock-coder` and the keyword `[mock:share]` selects the script (dev/wiremock/coder-share, ours, not vendored;
# `cargo xtask check agent-mocks` plays it). The script, one model call each: `start_scratch`; `write_file` chart.svg (an SVG with a
# script and two event handlers in it, on purpose); `write_file` report.json; `run` (makes square.png from base64, a binary file the
# model cannot write as text); `share_file` for each of the three; `ui_catalog`; `show` (a Text and two `Image`s, the SVG and the PNG,
# by the sha256 of the files); then the answer. The three files are dev/wiremock/coder-share/files/, the one source of the bytes
# (the script embeds them, and check agent-mocks asserts it does).
#
# The script speaks AG-UI, as the web does (docs/api/agui.md): one runAgent coder-share per run, the thread's state from
# getThread, its frames from connectThread, mode run, its log from exportThread. The
# catalog it sends is the one the web ships (version 9, a `ui-catalog/v2` document; `Image` has been in it since version 4), read from
# web/src/features/chat/lib/a2ui/catalog/catalog.json and catalog.lock.json (`forwardedProps["vymalo.uiCatalog"]`).
#
# It prints one ok or FAIL line per check and exits 1 if any failed:
#   * the shipped catalog is a `ui-catalog/v2` document (its `protocolVersion` is "1.0") and has an `Image`, and `coder-share` is
#     listed by listAgents;
#   * the run ends RUN_FINISHED (success) and the thread `done` (no gate, no pull request), with no `error` in its log;
#   * KEPT: the thread has exactly three file artifacts, `Chart`, `Square` and `Report`, in that order, in the AG-UI frames
#     (`vymalo.artifact`) and in the log (`artifact`). Each frame says `kind: "file"`, `href` equal to
#     /api/threads/<thread>/artifacts/<sha256>, the same hash in `sha256` (and it is the SHA-256 of the fixture file here: the
#     orchestrator hashed the bytes the coder made, and it did not alter them), the size of the fixture, its file name and the
#     media type it sniffed (image/svg+xml, image/png, application/json) and its `preview` (image, image, text); the log's
#     entry holds the reference and no bytes;
#   * ORDER: every file the surface places is in the thread before the surface is (the frame of its file comes first), and
#     the surface (`a2ui-surface`, its operations all saying `"version": "1.0"`, under the screen's catalogId) holds a Text and two `Image`s whose `artifact` are the hashes of the SVG
#     and the PNG, with an alt each, and no Image of the JSON; the model's `show` was accepted ("Shown to the person.") and each
#     `share_file` was answered "Shared <file> (<size> bytes, <type>).", and for an image with how to show it as well (" To show it in your
#     answer, write ![description](<file>).", adam-rs ADR 0033);
#   * SERVED: the `readArtifact` procedure for the hash of an href (through the edge, which adds the identity; the href is a name, ADR 0133)
#     answers a head with the type the worker kept and the size of the file, a disposition `inline` for these preview types, an
#     immutable private cacheControl and an etag of the hash (`nosniff` and the Content-Security-Policy are not served: a file is never a page); the PNG's and the JSON's bytes hash to `sha256`; the SVG inline is SANITIZED (no `<script`, no `on*` attribute, none of the
#     coder's markers, its shapes kept, so its hash is not the file's) and with `download: true` the ORIGINAL bytes (the hash is the
#     file's, an attachment named after the file, the script still in it); a download of the others equals the file too;
#   * NOT SERVED: another user's request for the same file is a 404 (not_found) (through the
#     edge with a token of the mock issuer for that user, a control request of the owner's beside it), and so is the
#     same hash under a thread that is the same person's but holds no such file, a thread that does not exist, a hash the thread
#     holds no file for, and a hash that is not 64 lowercase hex digits; a bad `download` value is refused by the schema (the old 400);
#   * the coder's model mock answered every request (no error, none unmatched).
# Exit status 0 when every check passed.
#
# Environment (defaults match compose.yaml on one machine):
#   BASE_URL         http://127.0.0.1:${EDGE_PORT:-8080}, the compose `edge`: oauth2-proxy in front of the API (ADR 0033)
#   AUTH_EMAIL       dev@example.com, the user: a token of the mock issuer (dev/auth-header.sh)
#   OTHER_EMAIL      someone-else@example.com, the other user of the 404 check (a user of dev/mock-oidc/users.json)
#   MOCK_OPENAI_URL  http://127.0.0.1:${MOCK_OPENAI_PORT:-8091}, the coder's model
#   CATALOG_FILE     web/src/features/chat/lib/a2ui/catalog/catalog.json        the screen's catalog
#   CATALOG_LOCK     web/src/features/chat/lib/a2ui/catalog/catalog.lock.json   its {version, digest}
#   FILES_DIR        dev/wiremock/coder-share/files   the three files the script makes
#   TIMEOUT          120    seconds to wait for a run to end
#
# It EMPTIES the request journal of `mock-openai` first, so run it on a stack you are not in the middle of another scenario on. Needs
# curl, jq and sha256sum (or shasum), and python3 for a v7 UUID; /proc or uuidgen, which make a v4, are the fallback. It runs against the `split` profile too (a worker keeps the file, the control plane serves it: the two
# must see the same directory). Verified by CI only, in .github/workflows/coder-e2e.yml.
set -eu

base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
email=${AUTH_EMAIL:-dev@example.com}
other_email=${OTHER_EMAIL:-someone-else@example.com}
# The API wants a bearer token of the mock issuer, not a header (ADR 0033): dev/auth-header.sh prints the header line.
# shellcheck disable=SC2034 # read by dev/lib/rpc.sh, which sends it with every call
id_header=$(sh "$(dirname "$0")/auth-header.sh" "$email")
other_header=$(sh "$(dirname "$0")/auth-header.sh" "$other_email")
openai=${MOCK_OPENAI_URL:-http://127.0.0.1:${MOCK_OPENAI_PORT:-8091}}
openai=${openai%/}
timeout=${TIMEOUT:-120}

root=$(cd "$(dirname "$0")/.." && pwd)
catalog_file=${CATALOG_FILE:-$root/web/src/features/chat/lib/a2ui/catalog/catalog.json}
catalog_lock=${CATALOG_LOCK:-$root/web/src/features/chat/lib/a2ui/catalog/catalog.lock.json}
files_dir=${FILES_DIR:-$root/dev/wiremock/coder-share/files}

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
finish() {
  if [ "$fail" -eq 0 ]; then echo "artifact e2e passed"; else echo "artifact e2e FAILED"; exit 1; fi
}

for f in "$catalog_file" "$catalog_lock" "$files_dir/chart.svg" "$files_dir/square.png" "$files_dir/report.json"; do
  if [ ! -f "$f" ]; then
    echo "FAIL $f does not exist (CATALOG_FILE and CATALOG_LOCK name the screen's catalog and its lock, FILES_DIR the files the script makes)"
    exit 1
  fi
done

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

uuid() { python3 -c 'import os,time;m=time.time_ns()//1000000;print("%08x-%04x-7%03x-%04x-%012x"%(m>>16,m&65535,int.from_bytes(os.urandom(2),"big")&4095,32768|int.from_bytes(os.urandom(2),"big")&16383,int.from_bytes(os.urandom(6),"big")))' 2>/dev/null || { echo 'uuid: python3 is missing, so this is a v4 id and recent will not be creation order' >&2; cat /proc/sys/kernel/random/uuid 2>/dev/null || uuidgen | tr 'A-F' 'a-f'; }; }

# A stream that ends is not a run that ended: the orchestrator ends every SSE stream after a minute (ADR 0082), and a
# coder run that makes three files and shares them takes minutes, so the client reopens the run from the last `id:` it
# saw and sees each later event once (dev/lib/rpc.sh).
# shellcheck disable=SC1091
. "$(dirname "$0")/lib/rpc.sh"

sha256_hex() { # the SHA-256 of stdin, as 64 lower-case hex digits
  if command -v sha256sum >/dev/null 2>&1; then sha256sum | cut -d ' ' -f 1; else shasum -a 256 | cut -d ' ' -f 1; fi
}

size_of() { wc -c < "$1" | tr -d ' '; }

# --- the files the coder makes, and what the thread must say about each ---------------------------------------------------
svg_sha=$(sha256_hex < "$files_dir/chart.svg")
png_sha=$(sha256_hex < "$files_dir/square.png")
json_sha=$(sha256_hex < "$files_dir/report.json")
svg_size=$(size_of "$files_dir/chart.svg")
png_size=$(size_of "$files_dir/square.png")
json_size=$(size_of "$files_dir/report.json")
echo "chart.svg $svg_sha ($svg_size bytes), square.png $png_sha ($png_size bytes), report.json $json_sha ($json_size bytes)"

catalog_id=$(jq -r '.catalogId' "$catalog_file")
version=$(jq -r '.version' "$catalog_lock")
digest=$(jq -r '.digest' "$catalog_lock")
protocol=$(jq -r '.protocolVersion // "nothing"' "$catalog_file")
if [ "$protocol" = "1.0" ]; then
  ok "the screen's catalog is a ui-catalog/v2 document (protocolVersion \"1.0\")"
else
  bad "the screen's catalog says protocolVersion '$protocol', want \"1.0\": a v0.9 catalog cannot be drawn by A2UI v1.0 (docs/api/ui-catalog-v2.md)"
  finish
fi
if jq -e '.components | has("Image")' "$catalog_file" >/dev/null 2>&1; then
  ok "the screen's catalog ($catalog_id, version $version) has an Image"
else
  bad "the shipped catalog has no Image: this scenario needs catalog version 4 or later"
  finish
fi

# --- the agent -------------------------------------------------------------------------------------------------------------
if agents=$(rpc listAgents 2>"$tmp/err"); then
  for a in coder-share chat; do
    if printf '%s' "$agents" | jq -e --arg a "$a" 'any(.[]; .id == $a)' >/dev/null 2>&1; then
      ok "listAgents lists $a"
    else
      bad "listAgents does not list $a (agents: $(printf '%s' "$agents" | jq -c '[.[].id]')): is this the app profile of compose.yaml, with dev/agents.yaml?"
      finish
    fi
  done
else
  bad "listAgents: $(head -c 300 "$tmp/err") $agents"
  finish
fi

code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 30 -X DELETE "$openai/__admin/requests" || true)
if [ "$code" = 200 ]; then ok "journal reset: $openai"; else bad "journal reset: $openai answered HTTP $code"; fi

# --- one run -----------------------------------------------------------------------------------------------------------------
thread=
n=0

# stream INPUT_FILE LABEL AGENT: POST the RunAgentInput to AGENT and wait for the run to end. Sets
#   outcome   how the run stream ended (success, interrupt, error: <code>, or empty)
#   state     the state the thread ended in
#   said      the words the agent spoke in this run (the assistant messages of its stream), joined
#   events    the file holding every frame of the thread so far (a JSON array)
stream() {
  _deadline=$(( $(date +%s) + timeout ))
  _code=$(rpc_frames_code "$tmp/run.frames" -t "$timeout" runAgent agentId="$3" body:=@"$1" 2>"$tmp/err")
  if [ "$_code" != 200 ]; then
    bad "$2: runAgent $3 answered HTTP ${_code:-none}: $(head -c 300 "$tmp/err") $(head -c 400 "$tmp/run.frames" 2>/dev/null)"
    finish
  fi
  rpc_run_to_end "$thread" "$tmp/run.frames" "$timeout"
  outcome=$(rpc_events_of "$tmp/run.frames" | jq -rs '[.[] | select(.type == "RUN_FINISHED" or .type == "RUN_ERROR")] | last
    | if . == null then "" elif .type == "RUN_ERROR" then "error: \(.code // "")" else (.outcome.type // "success") end' 2>/dev/null || true)
  # The words of each assistant message as a client keeps them (live deltas continue from their offset: docs/api/agui/words/live-text.md).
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
  echo "$2: the agent said: ${said:-<nothing>}"
}

# why EVENTS: what the thread said about a failure, to help whoever reads the log.
why() {
  jq -r '.[] | select(.type == "RUN_ERROR" or (.type == "ACTIVITY_SNAPSHOT" and (.activityType == "vymalo.status" or .activityType == "vymalo.error")))
         | "     \(.type) \(.activityType // "") \(.content.status // "") \(.content.message // .content.detail // .message // "")"' "$1" | head -n 20
}

# input_message TEXT [VERSION DIGEST CATALOG_FILE]: the RunAgentInput of a run with one new user message in $thread and,
# with the three more arguments, the catalog the screen sends under forwardedProps["vymalo.uiCatalog"] (the file is read as
# jq's input, so `.` is the catalog).
input_message() {
  n=$((n + 1))
  if [ "$#" -lt 4 ]; then
    jq -nc --arg thread "$thread" --arg run "$(uuid)" --arg msg "$(uuid)" --arg text "$1" '{
      threadId: $thread, runId: $run, state: {}, tools: [], context: [],
      messages: [{id: $msg, role: "user", content: $text}], forwardedProps: {}}'
    return
  fi
  jq -c --arg thread "$thread" --arg run "$(uuid)" --arg msg "$(uuid)" --arg text "$1" \
    --argjson version "$2" --arg digest "$3" '{
      threadId: $thread, runId: $run, state: {}, tools: [], context: [],
      messages: [{id: $msg, role: "user", content: $text}],
      forwardedProps: {"vymalo.uiCatalog": {catalogId: .catalogId, version: $version, digest: $digest, catalog: .}}}' "$4"
}

# requests: the bodies and statuses of the requests the coder's model mock got for mock-coder, oldest first (WireMock's journal
# lists the newest first), as a JSON array of {status, body}.
requests() {
  curl -s --max-time 30 "$openai/__admin/requests" |
    jq -c '[.requests | reverse | .[] | {status: .response.status, body: (.request.body | fromjson? // {})} | select(.body.model == "mock-coder")]' 2>/dev/null || echo '[]'
}

# tool_result REQUESTS CALL_ID: what the last request of REQUESTS that holds a tool result for CALL_ID says it was: a `function_call_output`
# item of its `input` on the Responses wire the coder speaks (adam-rs ADR 0097 W6, the default since 0.24.0), a `tool` message on Chat
# Completions.
tool_result() {
  printf '%s' "$1" | jq -r --arg id "$2" '[.[] | ((.body.messages // [])[] | select(.role == "tool" and .tool_call_id == $id) | .content),
    ((.body.input // [])[] | select(.type == "function_call_output" and .call_id == $id) | .output)] | last // empty'
}

thread=$(uuid)
echo "thread $thread"
echo
echo "run: [mock:share] with the screen's catalog (version $version)"
input_message '[mock:share] make me a small chart as an SVG, a picture and a report, and show them to me' "$version" "$digest" "$catalog_file" > "$tmp/run1.json"
stream "$tmp/run1.json" "run" coder-share
if [ "$outcome" = success ]; then
  ok "the run stream ended with RUN_FINISHED (success)"
else
  bad "the run stream ended with '${outcome:-no terminal event}', want RUN_FINISHED (success)"
fi
if [ "$state" = "done" ]; then
  ok "the thread ended done (no gate, and no pull request was asked for)"
else
  bad "the thread ended '${state:-unknown}' (after at most ${timeout}s), want done"
  why "$events"
fi
case $said in
  *chart.svg*square.png*report.json*) ok "the answer names the three files" ;;
  *) bad "the answer does not name chart.svg, square.png and report.json: '$said'" ;;
esac
if export_json "$thread" > "$tmp/export.json" 2>"$tmp/err"; then
  ok "exportThread"
else
  bad "exportThread $thread: $(head -c 300 "$tmp/err") $(head -c 300 "$tmp/export.json")"
  echo '{"events":[]}' > "$tmp/export.json"
fi
errors=$(jq -c '[.events[] | select(.kind == "error") | .data.message // .data] | map(tostring | .[0:120])' "$tmp/export.json" 2>/dev/null || echo '?')
if [ "$errors" = '[]' ]; then
  ok "the log holds no error (a file that could not be kept, or one over a limit, would be one)"
else
  bad "the log holds errors: $errors"
fi

# --- KEPT: the frames and the log ---------------------------------------------------------------------------------------------
# One entry per file, by the artifact's message id (a snapshot may be sent again), in the order they came.
frames=$(jq -c '[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.artifact")]
  | reduce .[] as $f ([]; if any(.[]; .messageId == $f.messageId) then . else . + [$f] end) | map(.content)' "$events" 2>/dev/null || echo '[]')
count=$(printf '%s' "$frames" | jq -r 'length')
if [ "$count" = 3 ]; then
  ok "the thread's frames hold exactly three file artifacts (vymalo.artifact)"
else
  bad "the thread's frames hold $count vymalo.artifact activities, want 3: $(printf '%s' "$frames" | jq -c 'map([.name, .kind, .sha256 // .uri // "-"])')"
fi
check_frame() { # check_frame NAME FILENAME MIME PREVIEW SHA SIZE
  _f=$(printf '%s' "$frames" | jq -c --arg n "$1" 'map(select(.name == $n)) | first // {}')
  _want="file|/api/threads/$thread/artifacts/$5|$5|$6|$2|$3|$4"
  _got=$(printf '%s' "$_f" | jq -r '[.kind, .href, .sha256, (.size | tostring), .filename, .mimeType, .preview] | map(. // "-") | join("|")')
  if [ "$_got" = "$_want" ]; then
    ok "frame $1: kind file, href /api/threads/<thread>/artifacts/<sha256> with the same hash, $6 bytes, $2, $3, preview $4"
  else
    bad "frame $1: kind|href|sha256|size|filename|mimeType|preview is '$_got', want '$_want'"
  fi
}
check_frame Chart chart.svg image/svg+xml image "$svg_sha" "$svg_size"
check_frame Square square.png image/png image "$png_sha" "$png_size"
check_frame Report report.json application/json text "$json_sha" "$json_size"
if [ "$(printf '%s' "$frames" | jq -r 'map(.name) | join(",")')" = "Chart,Square,Report" ]; then
  ok "the files arrived in the order they were shared (Chart, Square, Report)"
else
  bad "the files arrived as '$(printf '%s' "$frames" | jq -r 'map(.name) | join(",")')', want Chart,Square,Report"
fi

logged=$(jq -c '[.events[] | select(.kind == "artifact" and .data.file != null)]' "$tmp/export.json" 2>/dev/null || echo '[]')
if [ "$(printf '%s' "$logged" | jq -r 'map(.data.name + ":" + .data.file.sha256) | join(",")')" = "Chart:$svg_sha,Square:$png_sha,Report:$json_sha" ]; then
  ok "the log holds exactly three artifact events with a file: the same names and hashes, once each"
else
  bad "the log's artifacts with a file: $(printf '%s' "$logged" | jq -c 'map(.data.name + ":" + .data.file.sha256)'), want Chart:$svg_sha,Square:$png_sha,Report:$json_sha"
fi
# The bytes never reach the log: an artifact event holds a name, a type and the reference, and no content.
if printf '%s' "$logged" | jq -e 'all(.[]; .data.text == null and .data.raw == null and .data.uri == null and ((.data | tojson | length) < 600))' >/dev/null 2>&1; then
  ok "an artifact event of the log is a reference (name, type, sha256, size, file name), with no bytes, text or link"
else
  bad "an artifact event of the log holds more than a reference: $(printf '%s' "$logged" | jq -c '.[0].data' | head -c 400)"
fi

# --- ORDER: the files are in the thread before the surface that places them ---------------------------------------------------
surface_at=$(jq -r '[to_entries[] | select(.value.type == "ACTIVITY_SNAPSHOT" and .value.activityType == "a2ui-surface") | .key] | first // empty' "$events" 2>/dev/null || true)
surfaces=$(jq -r '[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "a2ui-surface") | .messageId] | unique | length' "$events" 2>/dev/null || echo '?')
if [ "$surfaces" = 1 ]; then
  ok "exactly one a2ui-surface"
else
  bad "$surfaces a2ui-surface activities, want exactly one"
fi
for pair in "chart.svg:$svg_sha" "square.png:$png_sha"; do
  file=${pair%%:*}
  sha=${pair#*:}
  at=$(jq -r --arg sha "$sha" '[to_entries[] | select(.value.type == "ACTIVITY_SNAPSHOT" and .value.activityType == "vymalo.artifact" and .value.content.sha256 == $sha) | .key] | first // empty' "$events" 2>/dev/null || true)
  if [ -n "$at" ] && [ -n "$surface_at" ] && [ "$at" -lt "$surface_at" ]; then
    ok "$file is in the thread (frame $at) before the surface that places it (frame $surface_at)"
  else
    bad "$file: its artifact frame is at '${at:-none}' and the surface at '${surface_at:-none}', want the file first"
  fi
done
operations=$(jq -c '[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "a2ui-surface")] | last | .content.a2ui_operations // []' "$events" 2>/dev/null || echo '[]')
versions=$(printf '%s' "$operations" | jq -r 'map(.version // "none") | unique | join(" ")')
if [ "$versions" = "1.0" ]; then
  ok "every operation of the surface says \"version\": \"1.0\""
else
  bad "the operations say version '${versions:-nothing}', want only \"1.0\" (operations: $(printf '%s' "$operations" | head -c 400))"
fi
surface_catalog=$(printf '%s' "$operations" | jq -r '[.[] | .createSurface? // empty] | first | .catalogId // empty')
if [ "$surface_catalog" = "$catalog_id" ]; then
  ok "createSurface names the screen's catalog ($catalog_id)"
else
  bad "createSurface names '${surface_catalog:-nothing}', want $catalog_id (operations: $(printf '%s' "$operations" | head -c 400))"
fi
components=$(printf '%s' "$operations" | jq -c '[.[] | .updateComponents? // empty | .components[]?]')
kinds=$(printf '%s' "$components" | jq -r 'map(.component) | join(" ")')
if [ "$(printf '%s' "$components" | jq -r '[.[] | select(.component == "Image") | .artifact] | sort | join(",")')" = "$(printf '%s\n%s\n' "$svg_sha" "$png_sha" | sort | tr '\n' ',' | sed 's/,$//')" ]; then
  ok "the surface holds two Images, of the SVG and of the PNG, by their sha256 (components: $kinds)"
else
  bad "the surface's Images are '$(printf '%s' "$components" | jq -r '[.[] | select(.component == "Image") | .artifact] | join(",")')', want the hashes of chart.svg and square.png (components: ${kinds:-none})"
fi
if printf '%s' "$components" | jq -e '[.[] | select(.component == "Image")] | length == 2 and all(.[]; (.alt | length > 0) and (has("url") | not) and (has("src") | not))' >/dev/null 2>&1; then
  ok "each Image has an alt and names no URL"
else
  bad "an Image has no alt or names a URL: $(printf '%s' "$components" | jq -c '[.[] | select(.component == "Image")]' | head -c 400)"
fi
if printf '%s' "$components" | jq -e 'map(select(.component == "Image" and .artifact == "'"$json_sha"'")) | length == 0' >/dev/null 2>&1; then
  ok "the JSON report is not drawn as an Image (it is only a file)"
else
  bad "the surface places report.json as an Image"
fi

reqs=$(requests)
# What the first request offers: its allowed set (`tool_choice` `allowed_tools`, adam-rs ADR 0097 decision 4: the tools array of a run is
# fixed and a restriction narrows the choice), else its `tools` (`.name` on Responses, `.function.name` on Chat Completions).
offered=$(printf '%s' "$reqs" | jq -r '.[0].body | (if (.tool_choice | type) == "object" and .tool_choice.type == "allowed_tools" then .tool_choice.tools else (.tools // []) end)
  | [.[] | (.name // .function.name)] | join(" ")')
for tool in start_scratch write_file run share_file ui_catalog show; do
  case " $offered " in
    *" $tool "*) ok "the model was offered $tool" ;;
    *) bad "the model was not offered $tool (tools: ${offered:-none}): is the image pinned in compose.yaml an adam-rs commit with share_file (0e44c14 or later)?" ;;
  esac
done
for pair in "sh-call-5:chart.svg:$svg_size:image/svg+xml:$svg_sha" "sh-call-6:square.png:$png_size:image/png:$png_sha" "sh-call-7:report.json:$json_size:application/json:$json_sha"; do
  id=${pair%%:*}
  rest=${pair#*:}
  file=${rest%%:*}
  rest=${rest#*:}
  size=${rest%%:*}
  rest=${rest#*:}
  type=${rest%%:*}
  sha=${rest#*:}
  # The line starts with this; an image's goes on with how to show it (adam-rs ADR 0033, since 0bfea49): by its file name, never a path,
  # since adam-rs 8847c28 (#110), how to use it as a picture of an option: by its sha256 (an `attachments` entry of a `questions` option
  # since adam-rs 9a78e28, #858, which removed `ask_user`), and, since adam-rs 8da1849 (#161, ADR 0044 slice 14), how a `show` block's
  # `Image` names it: by the same sha256 (`Artifact::shared_line`).
  want="Shared $file ($size bytes, $type)."
  case $type in
    image/*) want="$want To show it in your answer, write ![description]($file). To attach it to an option of a \`questions\` question, pass attachments [{sha256: \"$sha\"}]. In a \`show\` block, an \`Image\` names it: {component: \"Image\", artifact: \"$sha\", alt}." ;;
  esac
  got=$(tool_result "$reqs" "$id")
  case $got in
    "Shared $file ($size bytes, $type)."*) ok "share_file $file was answered \"Shared $file ($size bytes, $type).\" (the start of the line)" ;;
    *) bad "the result of share_file $file ($id) is '$(printf '%s' "$got" | head -c 300)', want it to start with 'Shared $file ($size bytes, $type).' (the result of the run that made square.png, sh-call-4: '$(tool_result "$reqs" sh-call-4 | head -c 300)')" ;;
  esac
  if [ "$got" = "$want" ]; then
    ok "and it is the whole line: \"$want\""
  else
    bad "the result of share_file $file ($id) is '$(printf '%s' "$got" | head -c 300)', want '$want'"
  fi
done
case $(tool_result "$reqs" sh-call-9) in
  *"Shown to the person"*) ok "show was accepted (\"Shown to the person.\"): the screen's catalog took both Images" ;;
  *) bad "the result of show (sh-call-9) is '$(tool_result "$reqs" sh-call-9 | head -c 300)', want \"Shown to the person.\"" ;;
esac
case $(tool_result "$reqs" sh-call-8) in
  *Image*) ok "ui_catalog told the model the screen has Image" ;;
  *) bad "the result of ui_catalog (sh-call-8) names no Image: '$(tool_result "$reqs" sh-call-8 | head -c 300)'" ;;
esac

# --- SERVED --------------------------------------------------------------------------------------------------------------------
# What the HTTP headers of the old route said, the head of the file stream says (ADR 0133): mediaType (Content-Type), contentDisposition,
# cacheControl, etag and size. `X-Content-Type-Options: nosniff` and the sandboxing `Content-Security-Policy` were for a browser that
# navigates to the file: a file is never a page now, the web reads it into a `blob:` URL, so the head does not carry them and the check
# of each is the check that the file is what the head says: its media type, and the number of bytes the head promised.

# head_field NAME: the member NAME of the head saved by `get`.
head_field() {
  rpc_head_field "$1" "$tmp/head"
}

# get THREAD SHA [ARGUMENT]: readArtifact as the dev user. Sets $status (200 for a file, else the status of the refusal: see dev/lib/rpc.sh),
# and leaves the head in $tmp/head and the body in $tmp/body. ARGUMENT is `download:=true` (the old `?download=1`) or any other member.
get() {
  if [ $# -ge 3 ]; then
    status=$(RPC_HEAD="$tmp/head" rpc_file "$tmp/body" readArtifact threadId="$1" sha256="$2" "$3" 2>"$tmp/err" || true)
  else
    status=$(RPC_HEAD="$tmp/head" rpc_file "$tmp/body" readArtifact threadId="$1" sha256="$2" 2>"$tmp/err" || true)
  fi
}

# serving_headers LABEL SHA TYPE_PREFIX SIZE: what every inline answer of a file carries, read from the head saved by `get`.
serving_headers() {
  _label=$1
  _sha=$2
  _ct=$(head_field mediaType)
  _cd=$(head_field contentDisposition)
  _ok=true
  case $_ct in "$3"*) ;; *) _ok=false ;; esac
  if [ "$_ok" = true ]; then ok "$_label: the media type is $_ct"; else bad "$_label: the media type is '$_ct', want $3"; fi
  if [ "$(head_field kind)" = head ] && [ "$(head_field size)" = "$4" ]; then ok "$_label: the head is a head (no redirect) and its size is $4"; else bad "$_label: the head says kind '$(head_field kind)' and size '$(head_field size)', want a head of $4 bytes"; fi
  case $_cd in inline*) ok "$_label: the disposition is $_cd" ;; *) bad "$_label: the disposition is '$_cd', want inline" ;; esac
  case $(head_field cacheControl) in
    *private*immutable* | *immutable*private*) ok "$_label: cacheControl is private and immutable ($(head_field cacheControl))" ;;
    *) bad "$_label: cacheControl is '$(head_field cacheControl)', want private, immutable" ;;
  esac
  if [ "$(head_field etag)" = "\"$_sha\"" ]; then ok "$_label: the etag is the hash"; else bad "$_label: the etag is '$(head_field etag)', want \"$_sha\""; fi
}

# The PNG and the JSON: the bytes are the file's.
for spec in "square.png:$png_sha:image/png:$png_size" "report.json:$json_sha:application/json:$json_size"; do
  file=${spec%%:*}
  rest=${spec#*:}
  sha=${rest%%:*}
  rest=${rest#*:}
  type=${rest%%:*}
  size=${rest#*:}
  get "$thread" "$sha"
  if [ "$status" = 200 ]; then
    ok "readArtifact $file: 200"
    serving_headers "readArtifact $file" "$sha" "$type" "$size"
    if [ "$(sha256_hex < "$tmp/body")" = "$sha" ] && [ "$(size_of "$tmp/body")" = "$size" ]; then
      ok "readArtifact $file: the body is $size bytes and its SHA-256 is the hash"
    else
      bad "readArtifact $file: the body is $(size_of "$tmp/body") bytes with SHA-256 $(sha256_hex < "$tmp/body"), want $size bytes and $sha"
    fi
  else
    bad "readArtifact $file: status ${status:-none}, want 200 ($(head -c 200 "$tmp/head" 2>/dev/null) $(head -c 200 "$tmp/err" 2>/dev/null))"
  fi
  get "$thread" "$sha" download:=true
  if [ "$status" = 200 ] && [ "$(sha256_hex < "$tmp/body")" = "$sha" ]; then
    case $(head_field contentDisposition) in
      attachment*"filename=\"$file\""*) ok "readArtifact $file download: an attachment named $file, the same bytes" ;;
      *) bad "readArtifact $file download: the disposition is '$(head_field contentDisposition)', want an attachment named $file" ;;
    esac
  else
    bad "readArtifact $file download: status ${status:-none} and body SHA-256 $(sha256_hex < "$tmp/body"), want 200 and $sha"
  fi
done

# The SVG: inline it is sanitized, as a download it is what the coder made.
get "$thread" "$svg_sha"
if [ "$status" = 200 ]; then
  ok "readArtifact chart.svg: 200"
  serving_headers "readArtifact chart.svg" "$svg_sha" image/svg+xml "$(size_of "$tmp/body")"
  inline_sha=$(sha256_hex < "$tmp/body")
  if grep -qi '<script' "$tmp/body" || grep -Eqi '[[:space:]]on[a-z]+[[:space:]]*=' "$tmp/body" || grep -q 'mock-xss' "$tmp/body"; then
    bad "readArtifact chart.svg: the inline SVG still holds a script, an event handler or a marker of the coder's: $(head -c 400 "$tmp/body")"
  else
    ok "readArtifact chart.svg: the inline SVG holds no <script, no on* attribute and none of the markers the coder put in"
  fi
  if grep -q '<rect' "$tmp/body" && grep -q '<circle' "$tmp/body" && grep -q '<svg' "$tmp/body"; then
    ok "readArtifact chart.svg: the drawing is kept (svg, rect, circle)"
  else
    bad "readArtifact chart.svg: the sanitized SVG lost its drawing: $(head -c 400 "$tmp/body")"
  fi
  if [ "$inline_sha" != "$svg_sha" ]; then
    ok "readArtifact chart.svg: the inline bytes are not the file's (sanitized, not passed through)"
  else
    bad "readArtifact chart.svg: the inline body is byte for byte the file the coder made, with its script: it was not sanitized"
  fi
else
  bad "readArtifact chart.svg: status ${status:-none}, want 200 ($(head -c 200 "$tmp/head" 2>/dev/null))"
fi
get "$thread" "$svg_sha" download:=true
if [ "$status" = 200 ] && [ "$(sha256_hex < "$tmp/body")" = "$svg_sha" ]; then
  case $(head_field contentDisposition) in
    attachment*"filename=\"chart.svg\""*) ok "readArtifact chart.svg download: an attachment named chart.svg, the original bytes (SHA-256 is the hash)" ;;
    *) bad "readArtifact chart.svg download: the disposition is '$(head_field contentDisposition)', want an attachment named chart.svg" ;;
  esac
  if [ "$(head_field kind)" = head ] && [ "$(head_field mediaType)" = image/svg+xml ] && [ "$(head_field size)" = "$(size_of "$tmp/body")" ]; then
    ok "readArtifact chart.svg download: a head of image/svg+xml with the size of the original bytes"
  else
    bad "readArtifact chart.svg download: the head says kind '$(head_field kind)', type '$(head_field mediaType)', size '$(head_field size)'"
  fi
else
  bad "readArtifact chart.svg download: status ${status:-none} and body SHA-256 $(sha256_hex < "$tmp/body"), want 200 and the file's $svg_sha"
fi

# --- NOT SERVED -----------------------------------------------------------------------------------------------------------------
# The same person, other arguments: each is the same not_found (a 404 on the old route; the status is what the refusal's code says).
expect_status() { # expect_status WANT DESCRIPTION THREAD SHA [ARGUMENT]: WANT is 404, or `invalid` for an argument the schema refuses
  _want=$1
  _what=$2
  shift 2
  get "$@"
  if [ "$_want" = invalid ]; then _got=$(rpc_invalid "$status"); else _got=$status; fi
  if [ "$_got" = "$_want" ]; then ok "$_what: $_want"; else bad "$_what: status ${status:-none}, want $_want ($(head -c 200 "$tmp/head" 2>/dev/null))"; fi
}
zeros=0000000000000000000000000000000000000000000000000000000000000000
expect_status 404 "a hash this thread holds no file for" "$thread" "$zeros"
expect_status 404 "a thread that does not exist" "$(uuid)" "$png_sha"
expect_status 404 "a hash in capital letters" "$thread" "$(printf '%s' "$png_sha" | tr 'a-f' 'A-F')"
expect_status 404 "a hash that is not 64 digits" "$thread" "$(printf '%s' "$png_sha" | cut -c 1-63)"
expect_status invalid "a download value that is not 0, 1, true or false (the old 400)" "$thread" "$png_sha" download=maybe

# Another user: a token of the mock issuer for another user of dev/mock-oidc/users.json, through the edge like the owner's. The owner's own
# request for the same file is the control, so that a failure points at the method and not at the 404.
owner_sha=$(read_artifact "$thread" "$png_sha" 2>"$tmp/err" | sha256_hex || true)
if [ "$owner_sha" = "$png_sha" ]; then
  ok "the owner's request for square.png (the control) is served"
  code=$(rpc_file /dev/null -H "$other_header" readArtifact threadId="$thread" sha256="$png_sha" 2>"$tmp/err" || true)
  if [ "$code" = 404 ]; then
    ok "another user ($other_email) asking for the same file gets a not_found (404)"
  else
    bad "another user ($other_email) asking for the same file got ${code:-none}, want 404 ($(head -c 300 "$tmp/err"))"
  fi
  code=$(rpc_file /dev/null -H "$other_header" readArtifact threadId="$thread" sha256="$svg_sha" download:=true 2>"$tmp/err" || true)
  if [ "$code" = 404 ]; then
    ok "another user asking for the download of chart.svg gets a not_found (404) too"
  else
    bad "another user asking for the download of chart.svg got ${code:-none}, want 404"
  fi
else
  bad "the control failed: the owner's request got SHA-256 '$owner_sha', want $png_sha; so the other user's 404 proves nothing ($(head -c 300 "$tmp/err"))"
fi

# The same person's other thread: a hash is no capability, the file belongs to the thread in the call.
thread_a=$thread
thread=$(uuid)
echo
echo "another thread of the same person (chat, \"hi\"): $thread"
input_message 'hi' > "$tmp/run2.json"
stream "$tmp/run2.json" "the other thread" chat
case $state in
  done | blocked) ok "the other thread ended $state" ;;
  *) bad "the other thread ended '${state:-unknown}' (after at most ${timeout}s), want done" ;;
esac
expect_status 404 "the hash of $thread_a's square.png asked of the person's other thread" "$thread" "$png_sha"

# --- the model's side ------------------------------------------------------------------------------------------------------------
echo
reqs=$(requests)
total=$(printf '%s' "$reqs" | jq -r '[.[] | select(.body | tojson | contains("[mock:share]"))] | length')
errors=$(printf '%s' "$reqs" | jq -r '[.[] | select(.status != 200)] | length')
if [ "$total" -ge 10 ] && [ "$errors" = 0 ]; then
  ok "the coder's model answered all $total requests of the script without an error"
else
  bad "the model mock got $total [mock:share] requests, $errors of them not answered 200 (want at least 10 and no error)"
fi
unmatched=$(curl -s --max-time 30 "$openai/__admin/requests/unmatched" | jq -r '.requests | length' 2>/dev/null || echo '?')
if [ "$unmatched" = 0 ]; then
  ok "mock-openai matched every request"
else
  bad "mock-openai saw $unmatched unmatched requests (see $openai/__admin/requests/unmatched)"
fi

finish
