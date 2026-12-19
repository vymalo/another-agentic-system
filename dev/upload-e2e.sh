#!/usr/bin/env sh
# System-level test of a large file handed from an agent to a person BY REFERENCE (`uploads/v1`, docs/api/uploads-v1.md, ADR 0058;
# parity gap 10): the real coder (the image the stack pins, as `coder-share`, no gate) makes an 11 MiB file and shares it with
# `share_file`; the file is over the coder's inline limit (10 MiB), so the coder asks the orchestrator's thread tools for a slot
# (`request_upload`), `PUT`s the bytes to the presigned URL of a real S3-compatible server (RustFS), and names the `uploadId` in an
# artifact that holds no bytes; the orchestrator `HEAD`-checks the object, commits it, and the API serves it to the thread's owner.
#
#   dev/upload-e2e.sh
#
# Start the stack with the override first (dev/compose.upload.yaml says why `run --rm rustfs-bucket` is its own step; the coder image
# is about 2.9 GB, linux/amd64 only):
#
#   export COMPOSE_PROFILES=app,s3
#   docker compose -f compose.yaml -f dev/compose.upload.yaml run --rm rustfs-bucket
#   docker compose -f compose.yaml -f dev/compose.upload.yaml up -d --build --wait
#
# The agent is `coder-share` and its model script `[mock:upload]` (dev/wiremock/coder-upload, ours; `dev/check-agent-mocks.sh` plays it):
# `start_scratch`; `run` (makes big.bin, 11 MiB of 0xff, a file the model cannot write as text); `share_file` big.bin; then the answer.
# The script speaks AG-UI as the web does (docs/api/agui.md): runAgent, getThread, connectThread, exportThread, readArtifact.
#
# It prints one ok or FAIL line per check and exits 1 if any failed:
#   * the stack is the upload stack: `coder-share` is listed, RustFS answers ready and holds the bucket `orch-test`;
#   * the run ends RUN_FINISHED (success) and the thread `done`, with no `error` in its log;
#   * OFFERED: the model was offered `share_file`, and its result is the line of a file shared by upload ("Shared big.bin
#     (application/octet-stream) by upload: ...", adam-rs `Artifact::by_reference_line`), which is what the coder says when it holds an
#     `uploadId` and no bytes; an inline file would say "Shared big.bin (11534336 bytes, ...)";
#   * PUT: RustFS holds the object `threads/<thread>/<sha256>`, `HEAD` answers 200 with the file's size, content type and checksum
#     (the bucket took the bytes from a presigned `PUT`, signed for exactly this key);
#   * NAMED: the thread has exactly one file artifact, `Big file`: in the frames (`vymalo.artifact`) and in the log (`artifact`) with the
#     `href` /api/threads/<thread>/artifacts/<sha256>, the same hash, the size, the file name and the media type, a reference with no
#     bytes, text or link;
#   * SECRET: the frames, the log and the export hold no URL of the bucket, no signature (`X-Amz`) and no `uploadId`;
#   * READ: readArtifact serves 11534336 bytes whose SHA-256 is the hash, inline and as a download, and another user gets a 404.
#
# What it does not prove (docs/api/uploads-v1/verified.md): AWS S3, the files host (Caddy) and Traefik in front of the bucket, a
# browser, and a run with no grant (the coder refuses it: adam-rs's own tests).
#
# Variables: BASE_URL (http://127.0.0.1:$EDGE_PORT or 8080), RUSTFS_URL (http://127.0.0.1:$RUSTFS_PORT or 9000), MOCK_OPENAI_URL
# (the journal of the coder's model, port 8091), TIMEOUT (120 s per wait), AUTH_EMAIL and OTHER_EMAIL (users of dev/mock-oidc/users.json).
# It EMPTIES the request journal of `mock-openai` first. Needs curl, jq, python3 and (sha256sum or shasum).
set -eu

base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
rustfs=${RUSTFS_URL:-http://127.0.0.1:${RUSTFS_PORT:-9000}}
rustfs=${rustfs%/}
bucket=orch-test
email=${AUTH_EMAIL:-dev@example.com}
other_email=${OTHER_EMAIL:-someone-else@example.com}
# shellcheck disable=SC2034 # read by dev/lib/rpc.sh, which sends it with every call
id_header=$(sh "$(dirname "$0")/auth-header.sh" "$email")
other_header=$(sh "$(dirname "$0")/auth-header.sh" "$other_email")
openai=${MOCK_OPENAI_URL:-http://127.0.0.1:${MOCK_OPENAI_PORT:-8091}}
openai=${openai%/}
timeout=${TIMEOUT:-120}

# The file the script makes: the same command, so the hash and the size are known here without reading the bytes back from the agent.
file_size=11534336
make_file() { head -c "$file_size" /dev/zero | tr '\0' '\377'; }

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
finish() {
  if [ "$fail" -eq 0 ]; then echo "upload e2e passed"; else echo "upload e2e FAILED"; exit 1; fi
}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

uuid() { python3 -c 'import os,time;m=time.time_ns()//1000000;print("%08x-%04x-7%03x-%04x-%012x"%(m>>16,m&65535,int.from_bytes(os.urandom(2),"big")&4095,32768|int.from_bytes(os.urandom(2),"big")&16383,int.from_bytes(os.urandom(6),"big")))'; }

# shellcheck disable=SC1091
. "$(dirname "$0")/lib/rpc.sh"

sha256_hex() { # the SHA-256 of stdin, as 64 lower-case hex digits
  if command -v sha256sum >/dev/null 2>&1; then sha256sum | cut -d ' ' -f 1; else shasum -a 256 | cut -d ' ' -f 1; fi
}
size_of() { wc -c < "$1" | tr -d ' '; }

make_file > "$tmp/big.bin"
sha=$(sha256_hex < "$tmp/big.bin")
size=$(size_of "$tmp/big.bin")
if [ "$size" != "$file_size" ]; then
  echo "FAIL the local copy of the file is $size bytes, want $file_size"
  exit 1
fi
echo "big.bin $sha ($size bytes)"

# s3_head KEY: a signed HEAD of RustFS (its dummy key, path style, as dev/compose.upload.yaml and compose.yaml say); the headers go to $tmp/s3head.
s3_head() {
  curl -sS -o /dev/null -D "$tmp/s3head" -w '%{http_code}' --max-time 30 -I --user minioadmin:minioadmin \
    --aws-sigv4 aws:amz:us-east-1:s3 "$rustfs/$bucket/$1" 2>"$tmp/err" || true
}
s3_header() { tr -d '\r' < "$tmp/s3head" | sed -n "s/^$1: *//Ip" | head -n 1; }

if [ "$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 "$rustfs/health/ready" || true)" = 200 ]; then
  ok "RustFS is ready ($rustfs)"
else
  bad "RustFS does not answer ready at $rustfs: is this the stack of dev/compose.upload.yaml with COMPOSE_PROFILES=app,s3?"
  finish
fi
if [ "$(s3_head "")" = 200 ]; then
  ok "the bucket $bucket exists"
else
  bad "the bucket $bucket is not there: run \`docker compose -f compose.yaml -f dev/compose.upload.yaml run --rm rustfs-bucket\` first"
  finish
fi

if agents=$(rpc listAgents 2>"$tmp/err"); then
  if printf '%s' "$agents" | jq -e 'any(.[]; .id == "coder-share")' >/dev/null 2>&1; then
    ok "listAgents lists coder-share"
  else
    bad "listAgents does not list coder-share (agents: $(printf '%s' "$agents" | jq -c '[.[].id]')): is this the app profile of compose.yaml?"
    finish
  fi
else
  bad "listAgents: $(head -c 300 "$tmp/err") $agents"
  finish
fi

code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 30 -X DELETE "$openai/__admin/requests" || true)
if [ "$code" = 200 ]; then ok "journal reset: $openai"; else bad "journal reset: $openai answered HTTP $code"; fi

thread=$(uuid)
echo "thread $thread"
jq -nc --arg thread "$thread" --arg run "$(uuid)" --arg msg "$(uuid)" \
  --arg text '[mock:upload] make an 11 MiB file and share it with me' '{
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [{id: $msg, role: "user", content: $text}], forwardedProps: {}}' > "$tmp/run1.json"

deadline=$(( $(date +%s) + timeout ))
rc=$(rpc_frames_code "$tmp/run.frames" -t "$timeout" runAgent agentId=coder-share body:=@"$tmp/run1.json" 2>"$tmp/err")
if [ "$rc" != 200 ]; then
  bad "runAgent coder-share answered HTTP ${rc:-none}: $(head -c 300 "$tmp/err") $(head -c 400 "$tmp/run.frames" 2>/dev/null)"
  finish
fi
rpc_run_to_end "$thread" "$tmp/run.frames" "$timeout"
outcome=$(rpc_events_of "$tmp/run.frames" | jq -rs '[.[] | select(.type == "RUN_FINISHED" or .type == "RUN_ERROR")] | last
  | if . == null then "" elif .type == "RUN_ERROR" then "error: \(.code // "")" else (.outcome.type // "success") end' 2>/dev/null || true)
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
  if [ "$(date +%s)" -ge "$deadline" ]; then break; fi
  sleep 2
done
events=$tmp/events.json
rpc_events connectThread threadId="$thread" mode=run 2>/dev/null | jq -s '.' > "$events" 2>/dev/null || echo '[]' > "$events"
echo "the agent said: ${said:-<nothing>}"

if [ "$outcome" = success ]; then
  ok "the run stream ended with RUN_FINISHED (success)"
else
  bad "the run stream ended with '${outcome:-no terminal event}', want RUN_FINISHED (success)"
fi
if [ "$state" = "done" ]; then
  ok "the thread ended done (no gate, no pull request)"
else
  bad "the thread ended '${state:-unknown}' (after at most ${timeout}s), want done"
  jq -r '.[] | select(.type == "RUN_ERROR" or (.type == "ACTIVITY_SNAPSHOT" and (.activityType == "vymalo.status" or .activityType == "vymalo.error")))
         | "     \(.type) \(.activityType // "") \(.content.status // "") \(.content.message // .content.detail // .message // "")"' "$events" | head -n 20
fi
case $said in
  *big.bin*) ok "the answer names big.bin" ;;
  *) bad "the answer does not name big.bin: '$said'" ;;
esac
if export_json "$thread" > "$tmp/export.json" 2>"$tmp/err"; then
  ok "exportThread"
else
  bad "exportThread $thread: $(head -c 300 "$tmp/err") $(head -c 300 "$tmp/export.json")"
  echo '{"events":[]}' > "$tmp/export.json"
fi
errors=$(jq -c '[.events[] | select(.kind == "error") | .data.message // .data] | map(tostring | .[0:160])' "$tmp/export.json" 2>/dev/null || echo '?')
if [ "$errors" = '[]' ]; then
  ok "the log holds no error (an upload the bucket or the orchestrator refused would be one: \"the file could not be kept\")"
else
  bad "the log holds errors: $errors"
fi

# OFFERED: what the model was told. The journal is the coder's model mock's.
reqs=$(curl -s --max-time 30 "$openai/__admin/requests" |
  jq -c '[.requests | reverse | .[] | {status: .response.status, body: (.request.body | fromjson? // {})} | select(.body.model == "mock-coder")]' 2>/dev/null || echo '[]')
offered=$(printf '%s' "$reqs" | jq -r '.[0].body | (if (.tool_choice | type) == "object" and .tool_choice.type == "allowed_tools" then .tool_choice.tools else (.tools // []) end)
  | [.[] | (.name // .function.name)] | join(" ")')
case " $offered " in
  *" share_file "*) ok "the model was offered share_file" ;;
  *) bad "the model was not offered share_file (tools: ${offered:-none})" ;;
esac
result=$(printf '%s' "$reqs" | jq -r --arg id uc-call-3 '[.[] | ((.body.messages // [])[] | select(.role == "tool" and .tool_call_id == $id) | .content),
  ((.body.input // [])[] | select(.type == "function_call_output" and .call_id == $id) | .output)] | last // empty')
want="Shared big.bin (application/octet-stream) by upload: the file is in the conversation's file store and the person gets it as a download."
if [ "$result" = "$want" ]; then
  ok "share_file was answered \"$want\": the coder held an upload id, not bytes"
else
  bad "the result of share_file (uc-call-3) is '$(printf '%s' "$result" | head -c 300)', want '$want' (is the card of the pinned adam image listing uploads/v1, and the orchestrator offering it? docs/api/uploads-v1/card-activation.md)"
fi

# PUT: the bucket holds the object under the key the slot was signed for.
key="threads/$thread/$sha"
if [ "$(s3_head "$key")" = 200 ]; then
  ok "RustFS holds $key"
  if [ "$(s3_header content-length)" = "$size" ]; then ok "the object is $size bytes"; else bad "the object's content-length is '$(s3_header content-length)', want $size"; fi
  if [ "$(s3_header content-type)" = application/octet-stream ]; then ok "the object's content type is the declared application/octet-stream"; else bad "the object's content type is '$(s3_header content-type)', want application/octet-stream"; fi
else
  bad "RustFS has no object $key (HEAD $(head -n 1 "$tmp/s3head" 2>/dev/null | tr -d "\r")): the coder's PUT did not arrive"
fi

# NAMED: the thread's one file, a reference.
frames=$(jq -c '[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.artifact")]
  | reduce .[] as $f ([]; if any(.[]; .messageId == $f.messageId) then . else . + [$f] end) | map(.content)' "$events" 2>/dev/null || echo '[]')
count=$(printf '%s' "$frames" | jq -r 'length')
if [ "$count" = 1 ]; then
  ok "the thread's frames hold exactly one file artifact (vymalo.artifact)"
else
  bad "the thread's frames hold $count vymalo.artifact activities, want 1: $(printf '%s' "$frames" | jq -c 'map([.name, .kind, .sha256 // .uri // "-"])')"
fi
want="Big file|file|/api/threads/$thread/artifacts/$sha|$sha|$size|big.bin|application/octet-stream"
got=$(printf '%s' "$frames" | jq -r 'first // {} | [.name, .kind, .href, .sha256, (.size | tostring), .filename, .mimeType] | map(. // "-") | join("|")')
if [ "$got" = "$want" ]; then
  ok "the frame: name, kind file, href /api/threads/<thread>/artifacts/<sha256> with the same hash, $size bytes, big.bin, application/octet-stream"
else
  bad "the frame's name|kind|href|sha256|size|filename|mimeType is '$got', want '$want'"
fi
logged=$(jq -c '[.events[] | select(.kind == "artifact" and .data.file != null)]' "$tmp/export.json" 2>/dev/null || echo '[]')
if [ "$(printf '%s' "$logged" | jq -r 'map(.data.name + ":" + .data.file.sha256 + ":" + (.data.file.size | tostring) + ":" + .data.file.filename) | join(",")')" = "Big file:$sha:$size:big.bin" ]; then
  ok "the log holds exactly one artifact event with a file: the same name, hash, size and file name"
else
  bad "the log's artifacts with a file: $(printf '%s' "$logged" | jq -c 'map(.data.name + ":" + .data.file.sha256)'), want Big file:$sha:$size:big.bin"
fi
if printf '%s' "$logged" | jq -e 'all(.[]; .data.text == null and .data.raw == null and .data.uri == null and ((.data | tojson | length) < 600))' >/dev/null 2>&1; then
  ok "the artifact event of the log is a reference (name, type, sha256, size, file name), with no bytes, text or link"
else
  bad "the artifact event of the log holds more than a reference: $(printf '%s' "$logged" | jq -c '.[0].data' | head -c 400)"
fi

# SECRET: the URL of a slot is a secret for minutes (docs/api/uploads-v1/security.md); nothing the thread keeps names it.
for what in "frames:$events" "export:$tmp/export.json"; do
  label=${what%%:*}
  path=${what#*:}
  if grep -Eqi 'x-amz|signature=|uploadid|rustfs:9000|[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+:9000' "$path"; then
    bad "the $label hold a URL of the bucket, a signature or an uploadId: $(grep -Eoi '.{40}(x-amz|signature=|uploadid|rustfs:9000).{40}' "$path" | head -n 1)"
  else
    ok "the $label hold no URL of the bucket, no signature and no uploadId"
  fi
done

# READ: the owner is served the bytes, anybody else gets a 404.
head_field() { rpc_head_field "$1" "$tmp/head"; }
status=$(RPC_HEAD="$tmp/head" rpc_file "$tmp/body" readArtifact threadId="$thread" sha256="$sha" 2>"$tmp/err" || true)
if [ "$status" = 200 ]; then
  ok "readArtifact: 200"
  if [ "$(size_of "$tmp/body")" = "$size" ] && [ "$(sha256_hex < "$tmp/body")" = "$sha" ]; then
    ok "readArtifact: the body is $size bytes and its SHA-256 is the hash (the bytes went agent, bucket, orchestrator, person unchanged)"
  else
    bad "readArtifact: the body is $(size_of "$tmp/body") bytes with SHA-256 $(sha256_hex < "$tmp/body"), want $size bytes and $sha"
  fi
else
  bad "readArtifact: status ${status:-none}, want 200 ($(head -c 200 "$tmp/head" 2>/dev/null) $(head -c 200 "$tmp/err" 2>/dev/null))"
fi
status=$(RPC_HEAD="$tmp/head" rpc_file "$tmp/body" readArtifact threadId="$thread" sha256="$sha" download:=true 2>"$tmp/err" || true)
if [ "$status" = 200 ] && [ "$(sha256_hex < "$tmp/body")" = "$sha" ]; then
  case $(head_field contentDisposition) in
    attachment*"filename=\"big.bin\""*) ok "readArtifact download: an attachment named big.bin, the same bytes" ;;
    *) bad "readArtifact download: the disposition is '$(head_field contentDisposition)', want an attachment named big.bin" ;;
  esac
else
  bad "readArtifact download: status ${status:-none} and body SHA-256 $(sha256_hex < "$tmp/body"), want 200 and $sha"
fi
code=$(rpc_file /dev/null -H "$other_header" readArtifact threadId="$thread" sha256="$sha" 2>"$tmp/err" || true)
if [ "$code" = 404 ]; then
  ok "another user ($other_email) asking for the same file gets a not_found (404)"
else
  bad "another user ($other_email) asking for the same file got ${code:-none}, want 404 ($(head -c 300 "$tmp/err"))"
fi

finish
