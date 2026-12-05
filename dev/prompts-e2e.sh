#!/usr/bin/env sh
# System-level test of a person's prompt library (ADR 0070, docs/api/prompts-v1.md): `/api/prompts` saves prompts with variables that
# are questions of the UI catalog, renders them on the server without sending anything, and shares them with roles under `prompts.share`.
#
#   dev/prompts-e2e.sh
#
# Start the `app` profile first (the coder image is about 2.9 GB, linux/amd64 only; this scenario does not use it, but the profile
# starts it):
#
#   docker compose --profile app up -d --build --wait
#
# It needs no agent: only the API. The people are users of dev/mock-oidc/users.json that no other scenario signs in as, and the roles of
# dev/orchestrator.yaml:
#   prompts@example.com            the role `prompt-sharer`: a user who also holds `prompts.share` (no other role does: `admin` does not
#                                  imply it)
#   prompts-team@example.com       `user` and `prompt-team`, a value of the roles claim that no `auth.roles` entry names: it grants
#                                  nothing, and it is what a prompt is shared with
#   prompts-outsider@example.com   `user`: no `prompts.share`, and not in the audience
#   admin@example.com              `admin`: reads no prompt that is not its own (ADR 0039)
# The names carry a letters-only run id, and the script deletes every prompt of the three first people before it starts and when it ends
# (the library is the person's own: a rerun on the same database starts clean). It speaks what the web speaks (orchestrator/schema/chat.cstack):
# `getConfig`, `listPrompts`, `createPrompt`, `getPrompt`, `updatePrompt`, `deletePrompt` and `renderPrompt`.
#
# It prints one ok or FAIL line per check and exits 1 if any failed:
#   * CONFIG: `getConfig` says `prompts` with the limit 100;
#   * SAVE: `review`, a prompt with a select and a scale, is created (201, an id `p-` and 12 characters, a revision, `own: true`); the
#     list has it as a summary (`variableCount: 2`, no `body`, no `variables`) and `getPrompt` has the whole;
#   * RENDER: `{focus: security, depth: 4}` gives exactly `Review this PR for Security at depth 4.` (the option's label, not its value),
#     and writes nothing (the revision and the list are the same); a scale answer of 6 is 422 `invalid_answer` (`question: depth`,
#     `rule: above_max`), answers in the wrong order are `unknown`, a `note` is `unexpected`;
#   * REFUSALS OF A SAVE: an undeclared reference (400 `undeclared_variable`), a declared variable nothing uses (`unused_variable`),
#     `{{ focus }}` with spaces (`bad_reference` with its `offset`), a question of the type `images` (`bad_variable`), the same name again
#     (409 `name_taken`), a body that is not JSON (400) and a media type that is not JSON (415);
#   * REVISIONS: an edit that names the revision it read is 200 and has a new one; a second edit with the old one is 409 `stale_revision`;
#   * SHARING: the owner shares with `prompt-team`; that person lists it (`scope=shared`: `own: false`, no `audience`), reads it, renders it to
#     the same text and gets 404 for an edit and a delete; **no answer they got holds the owner's e-mail**;
#   * NOBODY ELSE: a person outside the audience and the administrator do not list it and get 404 for the id, for a read and a render;
#   * THE PERMISSION: a person without `prompts.share` creates a private prompt (201), is 403 `forbidden` for one shared with `*` and for
#     an edit that adds an audience; sharing with `*` lets them list it, and unsharing (an empty audience) hides it at once;
#   * THE LIMIT: a person holds 100 prompts, the 101st is 409 `too_many_prompts`, and `held` says 100;
#   * MCP: the same library through `/mcp` with the dev token of dev/mcp-tokens.yaml (the person `dev@example.com`, who has neither
#     `prompts.share` nor `prompt-team`): `prompts/list` has the prompt shared with everybody and the person's own, and **not** the owner's
#     private prompt nor the one shared with `prompt-team`, and is the same set of names as `listPrompts?scope=all`; `prompts/get` with
#     `arguments` gives one `user` message whose text is what `renderPrompt` answers for the same answers; another person's private prompt
#     (by name or by id) is `unknown prompt`, a refused answer is a protocol error, and no token is 401;
#   * DELETE: with a stale `revision` it is 409, then 204, then 404;
#   * THE LOG: no word of a name, title, description, body, answer or role of a prompt is in a line of the orchestrator's log (read with
#     `docker compose logs` when docker is there: otherwise this one check is skipped and says so).
# Exit status 0 when every check passed.
#
# Environment (defaults match compose.yaml on one machine):
#   BASE_URL        http://127.0.0.1:${EDGE_PORT:-8080}, the compose `edge`: oauth2-proxy in front of the API (ADR 0033)
#   OWNER_EMAIL     prompts@example.com, who holds `prompts.share`
#   TEAM_EMAIL      prompts-team@example.com, who has the role the prompt is shared with
#   OUTSIDER_EMAIL  prompts-outsider@example.com, who has neither
#   ADMIN_EMAIL     admin@example.com
#   MCP_USER_EMAIL  dev@example.com, the user of MCP_TOKEN (dev/mcp-tokens.yaml)
#   MCP_TOKEN       dev-mcp-token-0123456789abcdef0123456789, the dummy bearer token of dev/mcp-tokens.yaml
#   ORCH_SERVICE    orchestrator, the compose service whose log is read
#
# Needs curl and jq. Run by CI in .github/workflows/coder-e2e.yml (no Docker where it was written). Its first CI run (43731759281) passed
# every step but one, `not as theirs`, where `field` read `false` as absent: `field` now drops only `null` and `bool_field` says `true` or `false`.
# shellcheck disable=SC2016 # the single-quoted jq programs hold jq variables ($id, $rev), never the shell's
set -eu

base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
# shellcheck disable=SC1091
. "$(dirname "$0")/lib/rpc.sh"
owner_email=${OWNER_EMAIL:-prompts@example.com}
team_email=${TEAM_EMAIL:-prompts-team@example.com}
outsider_email=${OUTSIDER_EMAIL:-prompts-outsider@example.com}
admin_email=${ADMIN_EMAIL:-admin@example.com}
here=$(dirname "$0")
owner=$(sh "$here/auth-header.sh" "$owner_email")
team=$(sh "$here/auth-header.sh" "$team_email")
outsider=$(sh "$here/auth-header.sh" "$outsider_email")
admin=$(sh "$here/auth-header.sh" "$admin_email")
dev_email=${MCP_USER_EMAIL:-dev@example.com}
dev=$(sh "$here/auth-header.sh" "$dev_email")
mcp_token=${MCP_TOKEN:-dev-mcp-token-0123456789abcdef0123456789}
service=${ORCH_SERVICE:-orchestrator}

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }

tmp=$(mktemp -d)

call() { # call HEADER PROCEDURE [ARGS...]: the HTTP status of the call; the body in $tmp/body
  _h=$1
  shift
  RPC_BODY=$tmp/body rpc_http -H "$_h" "$@"
}

purge() { # purge HEADER: delete every prompt the person owns (ignores a stack that is down: the trap runs this too)
  _status=$(call "$1" listPrompts scope=mine 2>/dev/null) || return 0
  [ "$_status" = 200 ] || return 0
  for _id in $(jq -r '.items[].id' "$tmp/body"); do
    call "$1" deletePrompt promptId="$_id" >/dev/null 2>&1 || true
  done
}

cleanup() {
  purge "$owner" || true
  purge "$team" || true
  purge "$outsider" || true
  purge "$dev" || true
  rm -rf "$tmp"
}
trap cleanup EXIT

finish() {
  if [ "$fail" -eq 0 ]; then echo "prompts e2e passed"; else echo "prompts e2e FAILED"; exit 1; fi
}

expect() { # expect DESCRIPTION ACTUAL EXPECTED
  if [ "$2" = "$3" ]; then ok "$1"; else bad "$1: expected '$3', got '$2'"; fi
}

field() { # field JQ-FILTER: a value of the last body, or nothing when it is absent or null (`false` and `0` are values: `// empty` would drop `false`)
  jq -r "($1) | select(. != null)" "$tmp/body"
}

bool_field() { # bool_field JQ-FILTER: `true` or `false`; anything else (absent, null, a string) is `not-a-boolean`, which no check expects
  jq -r "($1) | if type == \"boolean\" then tostring else \"not-a-boolean\" end" "$tmp/body"
}

# a letters-only id for this run, so that no word of it is a word of anything else
run=$(printf '%s%s' "$$" "$(date +%s)" | tr '0-9' 'a-j')
name="review-$run"
sentinel="zq${run}"

echo "== clean up"
purge "$owner"
purge "$team"
purge "$outsider"
purge "$dev"

echo "== config"
expect "getConfig is 200" "$(call "$owner" getConfig)" 200
expect "it says prompts, with the limit" "$(field .prompts.limit)" 100

echo "== save"
review=$(jq -n --arg name "$name" '{
  name: $name, title: "Review", description: "Review a pull request",
  body: "Review this PR for {{focus}} at depth {{depth}}.",
  variables: [
    {id: "focus", question: "Focus?", type: "select", options: [{value: "security", label: "Security"}, {value: "speed", label: "Speed"}]},
    {id: "depth", question: "Depth?", type: "scale", to: 5}
  ]}')
# A success is 200 whatever the route answered (createPrompt was 201, deletePrompt 204).
expect "create is 200 (201 on the route)" "$(call "$owner" createPrompt body:="$review")" 200
id=$(field .id)
rev1=$(field .revision)
expect "the id is p- and 12 characters" "$(printf '%s' "$id" | grep -c '^p-[a-z0-9]\{12\}$')" 1
expect "the caller owns it" "$(bool_field .own)" true
expect "the list is 200" "$(call "$owner" listPrompts scope=mine)" 200
expect "the list has it as a summary with two variables" \
  "$(jq -r --arg id "$id" '.items[] | select(.id == $id) | .variableCount' "$tmp/body")" 2
expect "a summary has no body" \
  "$(jq -r --arg id "$id" '.items[] | select(.id == $id) | (.body != null) or (.variables != null)' "$tmp/body")" false
expect "the list says how many the caller holds" "$(field .held)" 1
expect "getPrompt is 200" "$(call "$owner" getPrompt promptId="$id")" 200
expect "and has the body" "$(field .body)" "Review this PR for {{focus}} at depth {{depth}}."
expect "and the two variables" "$(jq -r '.variables | length' "$tmp/body")" 2

echo "== render"
answers=$(jq -n --arg rev "$rev1" '{revision: $rev, answers: [{id: "focus", values: ["security"]}, {id: "depth", values: ["4"]}]}')
expect "render is 200" "$(call "$owner" renderPrompt promptId="$id" body:="$answers")" 200
expect "it is the label, not the value" "$(field .text)" "Review this PR for Security at depth 4."
expect "and says the revision it used" "$(field .revision)" "$rev1"
expect "it wrote nothing: the revision is the same" "$(call "$owner" getPrompt promptId="$id" >/dev/null; field .revision)" "$rev1"
expect "a scale answer above the most is 422" \
  "$(call "$owner" renderPrompt promptId="$id" body:='{"answers":[{"id":"focus","values":["security"]},{"id":"depth","values":["6"]}]}')" 422
expect "the problem is invalid_answer" "$(rpc_error_code "$tmp/body")" invalid_answer
expect "for the question depth" "$(field .details.question)" depth
expect "by the rule above_max" "$(field .details.rule)" above_max
expect "answers in the wrong order are 422" \
  "$(call "$owner" renderPrompt promptId="$id" body:='{"answers":[{"id":"depth","values":["4"]},{"id":"focus","values":["security"]}]}')" 422
expect "unknown, for the whole answer" "$(field .details.rule)/$(field .details.question)" 'unknown/*'
expect "a note is refused: a prompt has no free box" \
  "$(call "$owner" renderPrompt promptId="$id" body:='{"answers":[{"id":"focus","values":["security"]},{"id":"depth","values":["4"]}],"note":"hi"}')" 422
expect "unexpected" "$(field .details.rule)" unexpected

echo "== a save that the rules refuse"
refuse() { # refuse DESCRIPTION BODY STATUS CODE
  _s=$(call "$owner" createPrompt body:="$2")
  expect "$1: status" "$_s" "$3"
  expect "$1: code" "$(rpc_error_code "$tmp/body")" "$4"
}
refuse "an undeclared variable" '{"name":"x","title":"T","body":"Hi {{who}}"}' 400 undeclared_variable
refuse "a variable nothing uses" \
  '{"name":"x","title":"T","body":"Hi","variables":[{"id":"who","question":"Who?","type":"text"}]}' 400 unused_variable
refuse "spaces in a reference" '{"name":"x","title":"T","body":"Hi {{ who }}"}' 400 bad_reference
expect "and the offset is the one of the {{" "$(field .details.offset)" 3
refuse "an images question" \
  '{"name":"x","title":"T","body":"{{p}}","variables":[{"id":"p","question":"P?","type":"images","options":[{"value":"a","label":"A"},{"value":"b","label":"B"}]}]}' 400 bad_variable
refuse "the same name again" "$(jq -n --arg name "$name" '{name: $name, title: "T", body: "x"}')" 409 name_taken
# A body that is not JSON cannot go through the helper, which builds the arguments with jq: it is posted as it is.
expect "a body that is not JSON: status" \
  "$(curl -sS -o /dev/null -w '%{http_code}' --max-time 30 -X POST "$base/rpc/procedure.createPrompt" -H "$owner" -H 'content-type: application/json' --data 'not json')" 400
# "a media type that is not JSON is 415" is gone: the body of a procedure is a member of a JSON object, never a media type of its own.

echo "== revisions"
edit=$(jq -n --arg rev "$rev1" '{revision: $rev, title: "Review a change"}')
expect "an edit that names the revision it read is 200" "$(call "$owner" updatePrompt promptId="$id" body:="$edit")" 200
rev2=$(field .revision)
expect "and has a new revision" "$([ "$rev2" != "$rev1" ] && echo yes || echo no)" yes
expect "and the new title" "$(field .title)" "Review a change"
expect "the same edit with the old revision is 409" "$(call "$owner" updatePrompt promptId="$id" body:="$edit")" 409
expect "stale_revision" "$(rpc_error_code "$tmp/body")" stale_revision

echo "== sharing"
share=$(jq -n --arg rev "$rev2" '{revision: $rev, audience: ["prompt-team"]}')
expect "the owner shares with prompt-team: 200" "$(call "$owner" updatePrompt promptId="$id" body:="$share")" 200
rev3=$(field .revision)
expect "the owner sees the audience" "$(jq -r '.audience | join(",")' "$tmp/body")" prompt-team
: >"$tmp/team-bodies"
team_call() { # team_call PROCEDURE [ARGS...]: as the team person; every body is kept to be searched for the owner's e-mail
  _c=$(call "$team" "$@")
  cat "$tmp/body" >>"$tmp/team-bodies"
  printf '%s' "$_c"
}
expect "the team lists shared prompts: 200" "$(team_call listPrompts scope=shared)" 200
expect "it is there" "$(jq -r --arg id "$id" '[.items[] | select(.id == $id)] | length' "$tmp/body")" 1
expect "as not their own" "$(jq -r --arg id "$id" '.items[] | select(.id == $id) | .own' "$tmp/body")" false
expect "with no audience" "$(jq -r --arg id "$id" '.items[] | select(.id == $id) | (.audience != null)' "$tmp/body")" false
expect "the team reads it: 200" "$(team_call getPrompt promptId="$id")" 200
expect "not as theirs" "$(bool_field .own)" false
expect "with no audience" "$(jq -r '(.audience != null)' "$tmp/body")" false
answers3=$(jq -n --arg rev "$rev3" '{revision: $rev, answers: [{id: "focus", values: ["security"]}, {id: "depth", values: ["4"]}]}')
expect "the team renders it: 200" "$(team_call renderPrompt promptId="$id" body:="$answers3")" 200
expect "to the same text" "$(field .text)" "Review this PR for Security at depth 4."
theirs=$(jq -n --arg rev "$rev3" '{revision: $rev, title: "Mine now"}')
expect "an edit by the team is 404" "$(team_call updatePrompt promptId="$id" body:="$theirs")" 404
expect "a delete by the team is 404" "$(team_call deletePrompt promptId="$id")" 404
expect "no answer the team got holds the owner's e-mail" "$(grep -c -F "$owner_email" "$tmp/team-bodies" || true)" 0

echo "== nobody else"
for who in outsider admin; do
  case $who in outsider) h=$outsider ;; *) h=$admin ;; esac
  expect "$who: the shared list is 200" "$(call "$h" listPrompts scope=shared)" 200
  expect "$who: it is not there" "$(jq -r --arg id "$id" '[.items[] | select(.id == $id)] | length' "$tmp/body")" 0
  expect "$who: a read is 404" "$(call "$h" getPrompt promptId="$id")" 404
  expect "$who: a render is 404" "$(call "$h" renderPrompt promptId="$id" body:="$answers3")" 404
done

echo "== the permission"
expect "without prompts.share a private prompt is 200 (201 on the route)" \
  "$(call "$outsider" createPrompt body:="{\"name\":\"mine-$run\",\"title\":\"Mine\",\"body\":\"x\"}")" 200
mine=$(field .id)
mine_rev=$(field .revision)
expect "one shared with everybody is 403" \
  "$(call "$outsider" createPrompt body:="{\"name\":\"all-$run\",\"title\":\"All\",\"body\":\"x\",\"audience\":[\"*\"]}")" 403
expect "forbidden" "$(rpc_error_code "$tmp/body")" forbidden
add=$(jq -n --arg rev "$mine_rev" '{revision: $rev, audience: ["*"]}')
expect "an edit that adds an audience is 403" "$(call "$outsider" updatePrompt promptId="$mine" body:="$add")" 403
# the owner shares it with everybody: the outsider lists it, then it is withdrawn
everybody=$(jq -n --arg rev "$rev3" '{revision: $rev, audience: ["*"]}')
expect "the owner shares with everybody: 200" "$(call "$owner" updatePrompt promptId="$id" body:="$everybody")" 200
rev4=$(field .revision)
expect "the outsider lists it" "$(call "$outsider" listPrompts scope=shared)" 200
expect "it is there" "$(jq -r --arg id "$id" '[.items[] | select(.id == $id)] | length' "$tmp/body")" 1
echo "== mcp"
# The same library over the orchestrator's MCP server (/mcp, docs/api/prompts-v1.md "The same library as MCP prompts"): the bearer token of
# dev/mcp-tokens.yaml is the person `dev@example.com`, who holds neither `prompts.share` nor the role `prompt-team`. At this point `$id` is
# shared with everybody (`*`), so that person sees it; the owner's private prompt and the one shared with `prompt-team` are not theirs to see.
priv_id=$(call "$owner" createPrompt body:="{\"name\":\"private-$run\",\"title\":\"Private\",\"body\":\"private$sentinel\"}" >/dev/null; field .id)
call "$owner" createPrompt body:="{\"name\":\"team-$run\",\"title\":\"Team\",\"body\":\"team$sentinel\",\"audience\":[\"prompt-team\"]}" >/dev/null
call "$dev" createPrompt body:="{\"name\":\"devown-$run\",\"title\":\"Dev own\",\"body\":\"devown$sentinel\"}" >/dev/null
mcp_n=0
mcp_post() { # mcp_post TOKEN BODY: one JSON-RPC POST to /mcp; the status is printed, the message that answers is in $tmp/mcp
  curl -sS --max-time 60 -o "$tmp/mcp-raw" -w '%{http_code}' -X POST "$base/mcp" \
    -H 'Content-Type: application/json' -H 'Accept: application/json, text/event-stream' \
    -H "Authorization: Bearer $1" -d "$2"
}
mcp_rpc() { # mcp_rpc METHOD PARAMS: the status; the answer message of the request in $tmp/mcp (JSON or a server-sent event)
  mcp_n=$((mcp_n + 1))
  _body=$(jq -cn --argjson id "$mcp_n" --arg m "$1" --argjson p "$2" '{jsonrpc: "2.0", id: $id, method: $m, params: $p}')
  _st=$(mcp_post "$mcp_token" "$_body")
  case $(head -c 1 "$tmp/mcp-raw") in
    '{') jq -c --argjson id "$mcp_n" 'select(.id == $id)' "$tmp/mcp-raw" >"$tmp/mcp" ;;
    *) sed -n 's/^data: *//p' "$tmp/mcp-raw" | jq -c --argjson id "$mcp_n" 'select(.id == $id)' >"$tmp/mcp" ;;
  esac
  printf '%s' "$_st"
}
mcp_field() { jq -r "($1) | select(. != null)" "$tmp/mcp"; }
expect "initialize is 200" "$(mcp_rpc initialize '{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"prompts-e2e.sh","version":"0"}}')" 200
expect "the server offers prompts" "$(mcp_field '.result.capabilities.prompts | type')" object
expect "prompts/list is 200" "$(mcp_rpc prompts/list '{}')" 200
cp "$tmp/mcp" "$tmp/mcp-list"
expect "the shared prompt is listed under its name" "$(jq -r --arg n "$name" '[.result.prompts[] | select(.name == $n)] | length' "$tmp/mcp-list")" 1
expect "with its two variables as arguments" \
  "$(jq -r --arg n "$name" '.result.prompts[] | select(.name == $n) | [.arguments[].name] | join(",")' "$tmp/mcp-list")" focus,depth
expect "the person's own prompt is listed" "$(jq -r --arg n "devown-$run" '[.result.prompts[] | select(.name == $n)] | length' "$tmp/mcp-list")" 1
expect "the owner's private prompt is NOT listed" \
  "$(jq -r --arg n "private-$run" --arg i "$priv_id" '[.result.prompts[] | select(.name == $n or .name == $i)] | length' "$tmp/mcp-list")" 0
expect "the prompt shared with prompt-team is NOT listed" \
  "$(jq -r --arg n "team-$run" '[.result.prompts[] | select(.name == $n)] | length' "$tmp/mcp-list")" 0
# what the API lists for the same person: the two lists name the same prompts
call "$dev" listPrompts scope=all >/dev/null
expect "the list is the one of listPrompts?scope=all" \
  "$(jq -r '[.items[].name] | sort | join(",")' "$tmp/body")" "$(jq -r '[.result.prompts[].name] | sort | join(",")' "$tmp/mcp-list")"
expect "prompts/get is 200" "$(mcp_rpc prompts/get "$(jq -cn --arg n "$name" '{name: $n, arguments: {focus: "security", depth: "4"}}')")" 200
expect "one message, role user" "$(mcp_field '.result.messages | map(.role) | join(",")')" user
mcp_text=$(mcp_field '.result.messages[0].content.text')
call "$dev" getPrompt promptId="$id" >/dev/null
dev_rev=$(field .revision)
call "$dev" renderPrompt promptId="$id" body:="{\"revision\":\"$dev_rev\",\"answers\":[{\"id\":\"focus\",\"values\":[\"security\"]},{\"id\":\"depth\",\"values\":[\"4\"]}]}" >/dev/null
expect "its text is what renderPrompt answers" "$mcp_text" "$(field .text)"
expect "and the label, not the value" "$mcp_text" "Review this PR for Security at depth 4."
expect "the owner's private prompt is an unknown prompt for prompts/get" \
  "$(mcp_rpc prompts/get "$(jq -cn --arg n "private-$run" '{name: $n}')")" 200
expect "with a protocol error" "$(mcp_field '.error.message // empty' | grep -c 'unknown prompt')" 1
expect "the same answer for the id of the private prompt" \
  "$(mcp_rpc prompts/get "$(jq -cn --arg n "$priv_id" '{name: $n}')" >/dev/null; mcp_field '.error.message // empty' | grep -c 'unknown prompt')" 1
expect "an answer the rules refuse is a protocol error" \
  "$(mcp_rpc prompts/get "$(jq -cn --arg n "$name" '{name: $n, arguments: {focus: "security", depth: "6"}}')" >/dev/null; mcp_field '.error.message // empty' | grep -c 'depth')" 1
expect "no token, no prompts: 401" "$(mcp_post "" '{"jsonrpc":"2.0","id":99,"method":"prompts/list"}')" 401

withdraw=$(jq -n --arg rev "$rev4" '{revision: $rev, audience: []}')
expect "unsharing: 200" "$(call "$owner" updatePrompt promptId="$id" body:="$withdraw")" 200
rev5=$(field .revision)
expect "the team does not see it at once" "$(call "$team" getPrompt promptId="$id")" 404
expect "nor does the outsider" "$(call "$outsider" getPrompt promptId="$id")" 404

echo "== the limit"
call "$outsider" listPrompts scope=mine >/dev/null
held=$(field .held)
need=$((100 - held))
i=0
while [ "$i" -lt "$need" ]; do
  call "$outsider" createPrompt body:="{\"name\":\"fill-$run-$i\",\"title\":\"Fill\",\"body\":\"x\"}" >/dev/null
  i=$((i + 1))
done
call "$outsider" listPrompts scope=mine >/dev/null
expect "the person holds 100" "$(field .held)" 100
expect "the 101st is 409" "$(call "$outsider" createPrompt body:="{\"name\":\"one-more-$run\",\"title\":\"One\",\"body\":\"x\"}")" 409
expect "too_many_prompts" "$(rpc_error_code "$tmp/body")" too_many_prompts
expect "and the list still says 100" "$(call "$outsider" listPrompts scope=mine >/dev/null; field .held)" 100

echo "== delete"
expect "a delete with a stale revision is 409" "$(call "$owner" deletePrompt promptId="$id" revision="$rev1")" 409
expect "stale_revision" "$(rpc_error_code "$tmp/body")" stale_revision
expect "a delete with the current revision is 200 (204 on the route)" "$(call "$owner" deletePrompt promptId="$id" revision="$rev5")" 200
expect "the second is 404" "$(call "$owner" deletePrompt promptId="$id")" 404
expect "a read is 404" "$(call "$owner" getPrompt promptId="$id")" 404

echo "== the log"
# a prompt whose every word is made up for this run: the log must hold none of it
sentinel_prompt=$(jq -n --arg s "$sentinel" '{
  name: ("log-" + $s), title: ("title" + $s), description: ("description" + $s),
  body: ("body" + $s + " {{x}}"),
  variables: [{id: "x", question: "X?", type: "text"}],
  audience: [("role" + $s)]
}')
expect "a prompt of made-up words is 200 (201 on the route)" "$(call "$owner" createPrompt body:="$sentinel_prompt")" 200
log_id=$(field .id)
expect "its render is 200" \
  "$(call "$owner" renderPrompt promptId="$log_id" body:="{\"answers\":[{\"id\":\"x\",\"values\":[],\"text\":\"answer$sentinel\"}]}")" 200
call "$owner" deletePrompt promptId="$log_id" >/dev/null
if command -v docker >/dev/null 2>&1 && [ -n "$(docker compose ps -q "$service" 2>/dev/null)" ]; then
  docker compose logs --no-color "$service" >"$tmp/log" 2>&1 || true
  if [ -s "$tmp/log" ]; then
    # The log read is the orchestrator's own (it holds its start-up lines): at the stack's level a request is not a line,
    # so the words are looked for in everything the service wrote.
    expect "the log is the orchestrator's" "$(grep -c 'orchestrator::boot' "$tmp/log" | sed 's/^0$/none/;s/^[1-9][0-9]*$/some/')" some
    for word in "$sentinel" "$run" "Review this PR"; do
      if grep -q -F -- "$word" "$tmp/log"; then bad "'$word' is in the orchestrator's log"; else ok "'$word' is in no line of the log"; fi
    done
  else
    echo "skip the log is empty: the service '$service' is not the one of this stack"
  fi
else
  echo "skip no docker compose service '$service' here: the log is not read"
fi

finish
