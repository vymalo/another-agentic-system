#!/usr/bin/env sh
# The chat API as a script speaks it: CrateStack RPC (ADR 0125), the only way the orchestrator serves it since 0.18. A script
# of this directory sources this file and calls a procedure by its name (orchestrator/schema/chat.cstack, public.cstack):
#
#   # shellcheck disable=SC1091   (the path is the script's own directory: shellcheck does not follow it)
#   . "$(dirname "$0")/lib/rpc.sh"
#   me=$(rpc getMe)
#   thread=$(rpc getThread threadId="$id")
#   rpc patchThread threadId="$id" body='{"title":"x"}' >/dev/null
#
# It reads the script's own variables, as dev/auth-header.sh and the scripts do: `base` (the edge, `http://127.0.0.1:8080`) and
# `id_header` (the line dev/auth-header.sh printed). RPC_BASE and RPC_AUTH name others, RPC_TIMEOUT (seconds, 60) bounds a call.
#
# The arguments of a procedure are one JSON object (ADR 0125): a path or query parameter is a member with its old name, the old JSON
# body is the member `body`, the header `Prompt-User-Signature` is `promptUserSignature` and `Last-Event-ID` is `lastEventId`.
# They are written after the procedure, one word each:
#
#   name=text        a text member                      threadId="$id"
#   name:=JSON       a member of any type               limit:=100   body:='{"cancel":false}'   archived:=true
#   name:=@FILE      a member that is the JSON in FILE  body:=@"$tmp/run.json"
#   {...}            a whole object, merged             '{"threadId":"x"}'
#
# A member that is not given is absent, which the schema reads as no value. The query parameters that are numbers in the schema
# (`limit`, `before`, `since`, `after` of a history, `lastEventId`) want `:=`; `before` of `listThreads` is text.
#
# What a call answers (every success is HTTP 200, whatever the old route said: 201, 202 and 204 are 200 now, and a call with no
# body answers `{}`; an error is `{code, message, details?}`, its status keeps the class of the old one, and the old Problem's `code`
# leads the message as `<code>: <detail>`):
#
#   rpc [OPTIONS] PROC [ARGS]          the body on stdout, without its `null` members (an absent optional is `null` in an answer); status 1 and "rpc: ..." on stderr when the status is not 2xx (the body,
#                                      an error, is still on stdout, as `curl --fail-with-body` does)
#   rpc_public PROC [ARGS]             the same for the procedures of public.cstack (`/public/rpc`), sent with no identity
#   rpc_http [OPTIONS] PROC [ARGS]     the HTTP status on stdout, always; the body in the file RPC_BODY names (nowhere when unset), the
#                                      response headers in the file RPC_HEADERS names (when set). Both are for this one call:
#                                      `RPC_BODY="$tmp/body" rpc_http getMe`
#   rpc_frames [OPTIONS] PROC [ARGS]   a `@stream` procedure (runAgent, connectThread, connectSharedThread,
#                                      connectPublicSharedThread): the frames, one JSON array of `{kind, id?, seq?, event?}`, on
#                                      stdout. It is the answer once the stream has ended, not while it is written
#   rpc_events [OPTIONS] PROC [ARGS]   the same, as the AG-UI events only (the `event` of each frame of kind `event`), one JSON per
#                                      line: what the `data:` lines of the old SSE stream were. Nothing on stdout when it fails
#   rpc_frames_code FILE [OPTIONS] PROC [ARGS]  rpc_frames into FILE, printing 200, the HTTP status or `refused`, as `curl -w` did
#   rpc_invalid STATUS                 `invalid` for 400, 406 and 422 (an argument the schema refuses), else STATUS
#   rpc_events_of FILE                 the events of a file of frames, as rpc_events prints them
#   rpc_error_code [FILE]              the old Problem's `code` of the error in FILE (stdin when none): `details.code` of a 401 or
#                                      a 403, the word that leads the message of any other
#   rpc_error_message [FILE]           the message of the error in FILE, `<code>: <detail>`
#   rpc_error_detail [FILE]            the detail alone: what the old Problem's `detail` said
#   rpc_run_to_end THREAD FILE TIMEOUT read a run to its end (see below)
#   rpc_args ARGS                      the JSON object ARGS write, on stdout
#   rpc_file FILE [OPTIONS] PROC [ARGS]  a file procedure (exportThread, readArtifact, readSharedArtifact, readPublicSharedArtifact,
#                                      readFile: a `@stream` of `FileFrame`, ADR 0133). The file's bytes go to FILE (nothing is written
#                                      when no file came), the first item (the `head`, the `redirect` or the error) in the file RPC_HEAD
#                                      names, and the status the old route would have answered on stdout (see below)
#   rpc_cat [OPTIONS] PROC [ARGS]      the same, with the bytes on stdout; status 1 and "rpc: ..." on stderr when no file came (the error
#                                      item is on stdout, as `curl --fail-with-body` did)
#   export_json THREAD [OPTIONS]       the export of a thread: the JSON document on stdout (`api GET /api/threads/{id}/export` was this)
#   read_artifact THREAD SHA [OPTIONS] the bytes of a kept file of a thread on stdout (`GET /api/threads/{id}/artifacts/{sha}`)
#   read_shared_artifact TOKEN SHA [OPTIONS]   and `GET /api/shared/{token}/artifacts/{sha}`
#   read_public_artifact TOKEN SHA [OPTIONS]   and `GET /api/public/shared/{token}/artifacts/{sha}` (no identity: -p is implied)
#   rpc_head_field NAME [FILE]         one member of the head in FILE (stdin when none), as the header of the old route said it:
#                                      mediaType, contentDisposition, cacheControl, etag, size, location; empty when it has none
#
# OPTIONS, before the procedure: `-a LINE` adds one more header line (repeat it for more); `-H LINE` sends LINE (`Authorization: Bearer ...`) instead of the script's `id_header`, as another
# person; `-p` calls the public schema (rpc_public is `rpc -p`); `-t SECONDS` bounds this call. Give `-H` after `-p` to send a line
# to the public schema, as the scripts that check what an identity header does there. RPC_STATUS holds the HTTP status of the
# last call that was not made in a `$(...)` (a stream refused before it opens is still a 200: it fails by what it holds).
#
# A stream that fails is not the same as one that ends: rpc_frames and rpc_events return 1 when the status is not 200, or when the
# array holds an item that is no frame (the error item of a refusal before the stream opens). They put the reason on stderr; the
# error body is on the stdout of rpc_frames, so that a script can show `head -c 300` of it as it showed the SSE body.
#
# Reading a run to its end, as a client must since ADR 0082: the orchestrator ends every stream after the deployment's lifetime
# (60 s by default), whatever the credential, and nothing of the log goes with it. A stream that ends is not a run that ended: the
# client reopens the run from the last `id` it saw, and sees each later event once. A script that reads a run to its end calls
# `rpc_run_to_end` after the runAgent whose frames it saved:
#
#   rpc_frames runAgent agentId="$agent" body:=@"$tmp/input.json" >"$tmp/run.json" 2>"$tmp/err" || bad "..."
#   rpc_run_to_end "$thread" "$tmp/run.json" "$timeout"
#
# It reopens `connectThread` with `mode=run` and `lastEventId` the last `id` the file holds (docs/api/agui.md, "Resume points"),
# appends the answer to the same file, and repeats until the file holds `RUN_FINISHED` or `RUN_ERROR`, or TIMEOUT passes. What it
# leaves is what one uninterrupted stream would have written: every frame once, in order. An append alone would not do:
#   * `id` is set on the last frame of a log event only, and never while a text message of the log is open, so what a cut
#     stream wrote after its last `id` is not a resume point. The reopen says it again from the cursor, so it is dropped first.
#   * a reopen replays from the cursor and then re-opens the run that is open there with a *preamble*: `RUN_STARTED`,
#     `SUBAGENT_STARTED` for the open invocation, `STATE_SNAPSHOT`, none of which carries an `id`. A client that already holds
#     the run drops the ones it holds, or a check that counts a run's frames counts the opening twice. The newer
#     `STATE_SNAPSHOT` stays: it is the state now.
#
# A file is a procedure too (ADR 0133). It leaves as a stream of `FileFrame` items and a script asks for the answer as JSON, which
# writes the whole sequence as one array: a `head` (`mediaType`, `contentDisposition`, `cacheControl`, `etag`, `size`: what the headers
# of the old route said), the `data` pieces (`Bytes` is an array of integers in JSON), or one `redirect` (`location`, `cacheControl`).
# `rpc_file` reassembles the bytes (it needs python3 for that) and prints, as `curl -w '%{http_code}'` of the old route did:
#   200   a head and every byte of it came (when the head has a `size`, the bytes are that many)
#   302   a redirect: the presigned URL is `location` of the head
#   the status of the refusal: the HTTP status when it is not 2xx, else the one of the error item's `code` (not_found 404,
#         invalid_argument and bad_request 400, permission_denied 403, unauthenticated 401, conflict 409, failed_precondition 412,
#         resource_exhausted 429, unavailable 503; any other code 500)
#   broken  a stream that holds a head and then an error item, or fewer bytes than its `size`: not a complete file
# The old route's Problem `code` of a refusal is `rpc_error_code "$RPC_HEAD"`. An upload (`uploadAttachment`, `uploadFile`) needs CBOR, as
# JSON cannot write a byte string: no script of this directory uploads. Plain HTTP stays for what is no procedure: /healthz, /readyz and
# the OAuth callback; a script sends those with curl and `id_header`.
#
# Needs curl and jq. POSIX sh; source it, do not run it. The names it defines start with `rpc` or `_rpc`.

# rpc_args ARGS: see the top of this file.
rpc_args() {
  _rpc_a='{}'
  for _rpc_w in "$@"; do
    case $_rpc_w in
      '{'*)
        _rpc_a=$(printf '%s' "$_rpc_a" | jq -c --argjson o "$_rpc_w" '. + $o') || return 2
        ;;
      *=*)
        _rpc_k=${_rpc_w%%=*}
        _rpc_v=${_rpc_w#*=}
        case $_rpc_k in
          *:)
            _rpc_k=${_rpc_k%:}
            case $_rpc_v in
              @*) _rpc_a=$(printf '%s' "$_rpc_a" | jq -c --arg k "$_rpc_k" --slurpfile v "${_rpc_v#@}" '.[$k] = $v[0]') || return 2 ;;
              *) _rpc_a=$(printf '%s' "$_rpc_a" | jq -c --arg k "$_rpc_k" --argjson v "$_rpc_v" '.[$k] = $v') || return 2 ;;
            esac
            ;;
          *) _rpc_a=$(printf '%s' "$_rpc_a" | jq -c --arg k "$_rpc_k" --arg v "$_rpc_v" '.[$k] = $v') || return 2 ;;
        esac
        ;;
      *)
        echo "rpc_args: '$_rpc_w' is no name=text, name:=JSON or {...}" >&2
        return 2
        ;;
    esac
  done
  printf '%s\n' "$_rpc_a"
}

# _rpc_run MODE [OPTIONS] PROC [ARGS]: the one call. MODE is body, http or frames.
_rpc_run() {
  _rr_mode=$1
  shift
  _rr_auth=${RPC_AUTH:-${id_header:-}}
  _rr_prefix=/rpc
  _rr_time=${RPC_TIMEOUT:-60}
  _rr_extra=
  while :; do
    case ${1:-} in
      -H) _rr_auth=$2; shift 2 ;;
      -p) _rr_auth=; _rr_prefix=/public/rpc; shift ;;
      -t) _rr_time=$2; shift 2 ;;
      -a) _rr_extra="${_rr_extra:+$_rr_extra
}$2"; shift 2 ;;
      *) break ;;
    esac
  done
  _rr_proc=${1:?rpc: no procedure}
  shift
  _rr_base=${RPC_BASE:-${base:-}}
  _rr_base=${_rr_base%/}
  if [ -z "$_rr_base" ]; then
    echo "rpc: no base URL (set base or RPC_BASE)" >&2
    return 2
  fi
  _rr_args=$(rpc_args "$@") || return 2
  _rr_file=$(mktemp)
  _rr_accept=application/json
  set -- -sS --max-time "$_rr_time" -o "$_rr_file" -w '%{http_code}' -X POST "$_rr_base$_rr_prefix/procedure.$_rr_proc" \
    -H 'content-type: application/json' -H "accept: $_rr_accept" --data-binary @-
  if [ -n "$_rr_auth" ]; then
    set -- "$@" -H "$_rr_auth"
  fi
  if [ -n "$_rr_extra" ]; then
    # one more header line per -a, whatever it holds but a line end
    while IFS= read -r _rr_line; do
      set -- "$@" -H "$_rr_line"
    done <<EOF_RPC_EXTRA
$_rr_extra
EOF_RPC_EXTRA
  fi
  if [ -n "${RPC_HEADERS:-}" ]; then
    set -- "$@" -D "$RPC_HEADERS"
  fi
  RPC_STATUS=$(printf '%s' "$_rr_args" | curl "$@" 2>"$_rr_file.err" || true)
  [ -n "$RPC_STATUS" ] || RPC_STATUS=000
  # A procedure writes an absent optional member as `null`; the old routes left it out, and a script reads it so (a member that is
  # there, or not, is what its jq tests). A success of body or http mode is therefore given without its null members, unless RPC_KEEP_NULLS
  # is set (a script that tests a `null` on purpose, as the price of a model with none).
  case ${RPC_KEEP_NULLS:+keep}:$_rr_mode:$RPC_STATUS in
    :body:2?? | :http:2??)
      if jq -c 'walk(if type == "object" then with_entries(select(.value != null)) else . end)' "$_rr_file" >"$_rr_file.sparse" 2>/dev/null; then
        mv "$_rr_file.sparse" "$_rr_file"
      else
        rm -f "$_rr_file.sparse"
      fi
      ;;
  esac
  _rr_rc=0
  case $_rr_mode in
    http | file)
      if [ -n "${RPC_BODY:-}" ]; then cat "$_rr_file" >"$RPC_BODY" 2>/dev/null || true; fi
      printf '%s' "$RPC_STATUS"
      ;;
    body)
      cat "$_rr_file"
      case $RPC_STATUS in
        2??) ;;
        *)
          echo "rpc: $_rr_proc answered HTTP $RPC_STATUS $(head -c 300 "$_rr_file.err")" >&2
          _rr_rc=1
          ;;
      esac
      ;;
    frames)
      cat "$_rr_file"
      if [ "$RPC_STATUS" != 200 ]; then
        echo "rpc: $_rr_proc answered HTTP $RPC_STATUS $(head -c 300 "$_rr_file.err")" >&2
        _rr_rc=1
      elif ! jq -e 'type == "array" and all(.[]; type == "object" and (.kind | IN("event", "cursor", "keepalive")))' "$_rr_file" >/dev/null 2>&1; then
        echo "rpc: $_rr_proc was refused before its stream opened: $(head -c 300 "$_rr_file")" >&2
        _rr_rc=1
      fi
      ;;
  esac
  rm -f "$_rr_file" "$_rr_file.err"
  # RPC_BODY and RPC_HEADERS are for the one call they are given to (`RPC_BODY=$tmp/body rpc_http ...`); a shell that keeps the
  # assignment of a function call must not keep it for the next one.
  unset RPC_BODY RPC_HEADERS
  return "$_rr_rc"
}

rpc() { _rpc_run body "$@"; }
rpc_public() { _rpc_run body -p "$@"; }
rpc_http() { _rpc_run http "$@"; }
rpc_frames() { _rpc_run frames "$@"; }

# rpc_frames_code FILE [OPTIONS] PROC [ARGS]: rpc_frames with the frames in FILE (the reason of a failure on stderr), and what the old
# `curl -w '%{http_code}'` of a run printed on stdout: `200` when the stream opened, `refused` when the call was refused (the answer is
# a 200 that holds the refusal as its item, or an error of class 4xx but 401: the status of a refusal before a stream is not kept, the
# code is what is left of it, rpc_error_code FILE), and the HTTP status for anything else (401 from the identity layer, 000 when nothing
# answered, 5xx).
rpc_frames_code() {
  _rfc_file=$1
  shift
  if rpc_frames "$@" >"$_rfc_file"; then
    echo 200
  elif [ "$RPC_STATUS" = 200 ]; then
    echo refused
  elif [ "${RPC_STATUS#4}" != "$RPC_STATUS" ] && [ "$RPC_STATUS" != 401 ]; then
    echo refused
  else
    echo "$RPC_STATUS"
  fi
}

# rpc_invalid STATUS: `invalid` for the statuses that say an argument is not one the schema takes (400, 406 and 422: what a value the
# types refuse is answered with is the schema layer's to say, and the old route's 400 and 422 were the handler's), else STATUS.
rpc_invalid() {
  case $1 in
    400 | 406 | 422) echo invalid ;;
    *) echo "$1" ;;
  esac
}

# rpc_events_of FILE: the events of a file of frames, one JSON per line.
rpc_events_of() {
  jq -c '.[]? | select(type == "object" and .kind == "event") | .event' "$1"
}

rpc_events() {
  _re_file=$(mktemp)
  _re_rc=0
  rpc_frames "$@" >"$_re_file" || _re_rc=$?
  if [ "$_re_rc" -eq 0 ]; then
    rpc_events_of "$_re_file"
  fi
  rm -f "$_re_file"
  return "$_re_rc"
}

# rpc_error_code [FILE]: the old Problem's `code` of an error body, empty when it has none.
rpc_error_code() {
  # The error of a refusal before a stream is an item of the array that is no frame: look in it too.
  jq -r '(if type == "array" then (map(select(type == "object" and (has("kind") | not))) | first // {}) else . end)
    | (.error // .) | (.details.code // ((.message // "") | capture("^(?<c>[a-z0-9_]+): ").c)) // empty' "${1:--}" 2>/dev/null || true
}

# rpc_error_message [FILE]: the message of an error body (the `<code>: <detail>` the old Problem's code and detail became), empty when
# it has none; looks in the items of an array as rpc_error_code does.
rpc_error_message() {
  jq -r '(if type == "array" then (map(select(type == "object" and (has("kind") | not))) | first // {}) else . end)
    | (.error // .) | .message // empty' "${1:--}" 2>/dev/null || true
}

# rpc_error_detail [FILE]: the detail of an error body, its message without the `<code>: ` that leads it.
rpc_error_detail() {
  rpc_error_message "$@" | sed 's/^[a-z0-9_]*: //'
}

# _rpc_terminal FILE: whether the run saved in FILE ended (a `RUN_FINISHED` or a `RUN_ERROR` frame).
_rpc_terminal() {
  jq -e 'type == "array" and any(.[]; type == "object" and .kind == "event" and (.event.type | IN("RUN_FINISHED", "RUN_ERROR")))' "$1" >/dev/null 2>&1
}

# _rpc_last_id FILE: the last resume point FILE holds (the `id` of its last frame that has one), empty when it holds none.
_rpc_last_id() {
  jq -r '[.[]? | select(type == "object" and .id != null) | .id] | last // empty' "$1" 2>/dev/null
}

# _rpc_truncate_to_cursor FILE: keep the frames of FILE up to and including its last one that carries an `id`, drop what the stream
# wrote after it. The reopen replays from that cursor, so nothing is lost.
_rpc_truncate_to_cursor() {
  if jq -c 'if type != "array" then . else
      . as $f | ([range(0; length) | select($f[.].id != null)] | last) as $k
      | (if $k == null then [] else $f[0:($k + 1)] end) end' "$1" >"$1.cut" 2>/dev/null; then
    mv "$1.cut" "$1"
  else
    rm -f "$1.cut"
  fi
}

# _rpc_compact FILE: FILE with each frame once. A frame whose `id` is already there is dropped, and so is a `RUN_STARTED` or
# `SUBAGENT_STARTED` whose run is (the preamble of a reopen, which re-opens the run the client holds). Everything else, in order.
_rpc_compact() {
  if jq -c 'if type != "array" then . else
      reduce .[] as $f ({ids: {}, runs: {}, out: []};
        ($f.id) as $id
        | (if $f.kind == "event" then $f.event else null end) as $e
        | (if $e == null then null elif $e.type == "SUBAGENT_STARTED" then $e.subagentRunId else $e.runId end) as $run
        | (if $e != null and ($e.type == "RUN_STARTED" or $e.type == "SUBAGENT_STARTED") then true else false end) as $opens
        | if $id != null and (.ids[($id | tostring)] // false) then .
          elif $opens and $run != null and (.runs[$run] // false) then .
          else .out += [$f]
            | (if $id != null then .ids[($id | tostring)] = true else . end)
            | (if $opens and $run != null then .runs[$run] = true else . end)
          end)
      | .out end' "$1" >"$1.compact" 2>/dev/null; then
    mv "$1.compact" "$1"
  else
    rm -f "$1.compact"
  fi
}

# rpc_run_to_end THREAD FILE TIMEOUT: read the run of THREAD in FILE to its end, reopening it as a stream that ends must be. FILE
# holds the frames of the runAgent that answered (a refusal is no run: nothing is reopened). Prints nothing; FILE is the run's frames,
# each once, from the run's start to its terminal event when one came within TIMEOUT seconds.
rpc_run_to_end() {
  _rt_thread=$1
  _rt_file=$2
  _rt_timeout=$3
  _rt_deadline=$(( $(date +%s) + _rt_timeout ))
  _rt_reopened=0
  _rt_quiet=0
  while ! _rpc_terminal "$_rt_file"; do
    if [ "$(date +%s)" -ge "$_rt_deadline" ]; then
      break
    fi
    _rt_cursor=$(_rpc_last_id "$_rt_file" || true)
    if [ -z "$_rt_cursor" ]; then
      # No resume point: the run wrote none (a refusal, or a stream cut before its first frame). Nothing to reopen.
      break
    fi
    if ! rpc_frames -t "$_rt_timeout" connectThread threadId="$_rt_thread" mode=run lastEventId:="$_rt_cursor" >"$_rt_file.reopen" 2>/dev/null; then
      # 404 (the thread is gone) or a refusal: no reopen will say the rest of this run, and what the stream wrote is left as it is.
      rm -f "$_rt_file.reopen"
      break
    fi
    _rt_reopened=1
    _rt_events=$(jq '[.[] | select(.kind == "event")] | length' "$_rt_file.reopen" 2>/dev/null || echo 0)
    # What the cut stream wrote after its last resume point is not a resume point: the reopen says it again.
    _rpc_truncate_to_cursor "$_rt_file"
    jq -c -s '.[0] + .[1]' "$_rt_file" "$_rt_file.reopen" >"$_rt_file.joined" && mv "$_rt_file.joined" "$_rt_file"
    rm -f "$_rt_file.reopen" "$_rt_file.joined"
    if [ "$_rt_events" -eq 0 ]; then
      # The stream ended at once: no run is open at the cursor and the log holds nothing after it. Three of those and the log is
      # not going to say a terminal event (a cancelled or dropped run).
      _rt_quiet=$(( _rt_quiet + 1 ))
      if [ "$_rt_quiet" -ge 3 ]; then
        break
      fi
      sleep 1
    else
      _rt_quiet=0
    fi
  done
  if [ "$_rt_reopened" = 1 ]; then
    _rpc_compact "$_rt_file"
  fi
}

# rpc_file FILE [OPTIONS] PROC [ARGS]: see the top of this file. Always returns 0: the status it prints is the answer.
rpc_file() {
  _rf_out=$1
  shift
  : >"$_rf_out" # no stale bytes of an earlier call stay when this one brings no file
  _rf_raw=$(mktemp)
  _rf_status=$(RPC_BODY=$_rf_raw _rpc_run file "$@") || true
  _rf_head=${RPC_HEAD:-}
  unset RPC_HEAD
  [ -n "$_rf_status" ] || _rf_status=000
  RPC_STATUS=$_rf_status
  # What kind the first item is: head, redirect, or an error (an item with no `kind`), and the status that says it.
  _rf_first=$(jq -c 'if type == "array" then (.[0] // {}) else . end | del(.data)' "$_rf_raw" 2>/dev/null || echo '{}')
  [ -n "$_rf_first" ] || _rf_first='{}'
  [ -z "$_rf_head" ] || printf '%s\n' "$_rf_first" >"$_rf_head"
  _rf_kind=$(printf '%s' "$_rf_first" | jq -r '.kind // "error"' 2>/dev/null || echo error)
  case $_rf_status:$_rf_kind in
    2??:head)
      if _rf_bytes "$_rf_raw" "$_rf_out"; then
        _rf_size=$(printf '%s' "$_rf_first" | jq -r '.size // empty')
        _rf_got=$(jq '[.[] | select(.kind == "data") | (.data // [])[]] | length' "$_rf_raw")
        if [ -n "$_rf_size" ] && [ "$_rf_got" != "$_rf_size" ]; then
          echo "rpc: ${*:-} gave $_rf_got bytes, its head says $_rf_size" >&2
          _rf_status=broken
        else
          _rf_status=200
        fi
      else
        _rf_status=broken
      fi
      ;;
    2??:redirect) _rf_status=302 ;;
    2??:*)
      # a 200 whose first item is no head: the refusal before the file opened
      _rf_status=$(printf '%s' "$_rf_first" | jq -r '
        {unauthenticated: 401, permission_denied: 403, forbidden: 403, not_found: 404, conflict: 409, aborted: 409,
         failed_precondition: 412, resource_exhausted: 429, too_many_requests: 429, unavailable: 503, invalid_argument: 400,
         bad_request: 400}[.code // ""] // 500' 2>/dev/null || echo 500)
      ;;
  esac
  rm -f "$_rf_raw"
  printf '%s' "$_rf_status"
}

# _rf_bytes RAW OUT: the bytes of the `data` items of RAW (an array of FileFrame items) into OUT. Fails when an item is an error
# (a stream that broke after its head), or when there is no head first.
_rf_bytes() {
  jq -e 'type == "array" and .[0].kind == "head" and all(.[]; type == "object" and (.kind | IN("head", "data")))' "$1" >/dev/null 2>&1 || return 1
  jq -c '[.[] | select(.kind == "data") | (.data // [])[]]' "$1" |
    python3 -I -c 'import sys, json; sys.stdout.buffer.write(bytes(json.load(sys.stdin)))' >"$2"
}

# rpc_cat [OPTIONS] PROC [ARGS]: see the top of this file.
rpc_cat() {
  _rc_tmp=$(mktemp -d)
  _rc_head=$_rc_tmp/head
  _rc_code=$(RPC_HEAD=$_rc_head rpc_file "$_rc_tmp/file" "$@") || true
  _rc_rc=0
  case $_rc_code in
    200) cat "$_rc_tmp/file" ;;
    *)
      cat "$_rc_head" 2>/dev/null || true
      echo "rpc: ${*:-} gave no file: $_rc_code $(head -c 300 "$_rc_head" 2>/dev/null)" >&2
      _rc_rc=1
      ;;
  esac
  rm -rf "$_rc_tmp"
  return "$_rc_rc"
}

# rpc_head_field NAME [FILE]
rpc_head_field() {
  jq -r --arg n "$1" '.[$n] // empty' "${2:--}" 2>/dev/null || true
}

export_json() { # export_json THREAD [OPTIONS]
  _ej_thread=${1:?export_json: no thread}
  shift
  rpc_cat "$@" exportThread threadId="$_ej_thread"
}

read_artifact() { # read_artifact THREAD SHA [OPTIONS]
  _ra_thread=${1:?read_artifact: no thread}
  _ra_sha=${2:?read_artifact: no hash}
  shift 2
  rpc_cat "$@" readArtifact threadId="$_ra_thread" sha256="$_ra_sha"
}

read_shared_artifact() { # read_shared_artifact TOKEN SHA [OPTIONS]
  _rs_token=${1:?read_shared_artifact: no token}
  _rs_sha=${2:?read_shared_artifact: no hash}
  shift 2
  rpc_cat "$@" readSharedArtifact token="$_rs_token" sha256="$_rs_sha"
}

read_public_artifact() { # read_public_artifact TOKEN SHA [OPTIONS]
  _rp_token=${1:?read_public_artifact: no token}
  _rp_sha=${2:?read_public_artifact: no hash}
  shift 2
  rpc_cat -p "$@" readPublicSharedArtifact token="$_rp_token" sha256="$_rp_sha"
}
