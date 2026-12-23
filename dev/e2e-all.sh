#!/usr/bin/env sh
# Runs every scenario script of the local stack against a running `app` profile, one after the other, and
# prints a summary. This is the "does my stack work" command.
#
#   docker compose --profile app up -d --build --wait     # once (the first build takes several minutes)
#   dev/e2e-all.sh                                        # every scenario
#   dev/e2e-all.sh verify mcp                             # only these
#   VERBOSE=1 dev/e2e-all.sh                              # stream every script's own output
#
# The scenarios, each one script of this directory, or `cargo xtask dev e2e <scenario>` where the last column says `xtask:`
# (the header of a script, or of tools/xtask/src/dev/e2e/<scenario>.rs, says exactly what it asserts):
#
#   greeting          "hi" gets a greeting that says the coder's name, not a task    xtask: e2e greeting
#   agents            three agents (coder, chat, researcher); each answers in its     agents-e2e.sh
#                     role on the mocks, the researcher with a source it searched for;
#                     the chat starts its planner once and waits for its report, and
#                     once as a kept-open child session, with subagent_start, on the real adam
#   questions         the coder asks three questions as one set, a broken answer is   xtask: e2e questions
#                     refused with its code, a good one reaches it as data
#   cards             the researcher searches and answers with one surface of cards    cards-e2e.sh
#                     and a graph under the web's catalog; an older screen keeps the
#                     thread's catalog; a screen without Cards gets words only
#   tools             a web search is attached to a chat (the run that creates the   tools-e2e.sh
#                     thread names it); the chat's model calls the relayed tool
#                     `websearch__web_search` and answers from its result; the call is
#                     ONE step with the icon `mcp-server:websearch`, its input and its
#                     output; the search is sent the configured bearer and header and
#                     no secret is in the export, the frames or the model's requests;
#                     after a detach the tool is still in the run's array (adam-rs ADR 0097),
#                     its call is refused before the server, and the chat answers
#                     "No web search attached";
#                     listToolServers lists the server with its icon; a plain
#                     agent's capabilities have no thread-tools key
#   steer             a message sent while an agent works (the chat on a model that   xtask: e2e steer
#                     calls a tool, then takes 20 s): Send is read by the running task, whose next model
#                     request ends with it, in one job with no second one after the
#                     turn; Stop & send ends the task `canceled` within 5 s, job 2
#                     starts and continues it, and the abandoned job is never judged
#   reasoning         a model that thinks before it answers (the chat on a model that  xtask: e2e reasoning
#                     writes `reasoning_content`, `[mock:think]`): the AG-UI stream has
#                     one reasoning span, in the order the protocol requires and before
#                     the reply, the log one `agent_reasoning` with the whole text and
#                     nowhere else, a reconnect says it once, and a second message's
#                     model request carries none of it (it is never sent back)
#   mentions          the owner's football sentence, mentioning @researcher @browser     mentions-e2e.sh
#                     @coder: a mention of nobody is 422 and writes nothing; the chat's
#                     model asks the three (WireMock agents) with `ask_agent`, one after
#                     the other: three `ask_started` by `main` in order, each
#                     `ask_finished` completed, each agent sent only its own request in
#                     its own context, the final message names all three answers, and
#                     the AG-UI stream has SUBAGENT_STARTED sub-ask-1..3 under the chat
#                     agent's run (the asked agents are mocks: no child steps, see the
#                     script's header)
#   browser           the browser agent (ADR 0057): a person mentions @browser to the     browser-e2e.sh
#                     chat, whose model asks it with `ask_agent`; the browser (adam-agent
#                     beside obscura) resets, opens dev/browser-site, reads it and takes a
#                     screenshot; its answer and the chat's hold words only that page has,
#                     the browser's model was offered only its allow-listed tools, the
#                     screenshot is shared (asked directly, a file of the thread), and
#                     obscura refuses a request without its bearer
#   usage             token usage (ADR 0056): mock-usage (a WireMock agent that lists  xtask: e2e usage
#                     usage/v1) reports three calls, one under a sub-agent step, one
#                     said twice: three `model_usage` attributed to the agent or the
#                     step, the totals read from the task (`model_usage_total`, with
#                     the task's `sandbox`: the time a pod's commands used), the AG-UI
#                     `vymalo.usage`, `vymalo.usage_total` and RUN_FINISHED.usage;
#                     mock-coder, whose card does not list it, is asked for none and
#                     its thread has none
#   usage-ledger      the usage ledger of the people (ADR 0065): first, a child     usage-ledger-e2e.sh
#                     round of mock-sessions that outlives its parent's task is
#                     counted once in the difference of a month (one task, the
#                     helper's tokens once; this part runs on every run); then
#                     two threads of mock-usage, each run to its end, by a user no other scenario
#                     uses; getMyUsage answers tasks 2, per model the sum of the
#                     two tasks' totals priced by the table of orchestrator.yaml
#                     (glm-5.3 priced by hand, glm-5.3-mini unpriced: price null,
#                     complete false, named), the sandbox priced and a total that is the
#                     sum of the priced lines; another user reads an empty complete
#                     month and ?owner= is 400; a bad month is 400, no token 401; one
#                     thread is deleted and the answer is the same; none of the threads'
#                     words in it
#   tier              the access tier (ADR 0061): mock-tiered (a WireMock agent that   xtask: e2e tier
#                     lists access-tier/v1) has its tiers in the capabilities; a message
#                     that names one is logged with it, sent under the extension's URI
#                     with the extension activated, and the tier the agent echoes is
#                     logged on its status; each message names its own tier and one that
#                     names none activates nothing; a word that is not a tier is 400 and
#                     a tier for mock-coder, whose card does not list it, is 422, with no
#                     thread written
#   tier-real         the access tier on the REAL coder (ADR 0061): coder-share (adam-coder, no     xtask: e2e tier-real
#                     gate) lists plan, edits and auto in its capabilities (MAX_ACCESS_TIER is
#                     unset: the cap is auto); the same two scripted calls (start_scratch,
#                     write_file) are refused at plan, with the coder's own result in the model's
#                     next request, and allowed at edits; the coder's echo of the tier is logged
#                     on its status; bypass, above the cap, is a 422 and writes nothing
#   person            a linked GitHub account on the REAL coder (ADR 0064): coder-person asks a mock      xtask: e2e person
#                     GitHub, with the person's own leased token, before it clones or pushes: an
#                     unlinked person is refused; after linking, a repository they may push to is
#                     worked on, one they cannot see is refused with nothing cloned, one they may
#                     only read is not pushed to; a 401 leads to one new lease; GitHub down is a
#                     refusal and never the coder's own credential; a deleted thread leaves the
#                     link, an unlink deletes the grant; no token is in an answer, a log or a
#                     database (needs docker: it reads the git server's log)
#   pick              the model and the reasoning effort of a message (ADR 0086): mock-pick (a WireMock agent that lists model-pick/v1 and
#                     reasoning/v1) is read from listAgents; a message that names an alias and a level is logged with it and sent with
#                     both extensions activated and each member in its metadata; each message names its own and one that names none carries
#                     no member; an alias or level the card does not offer, and a model for mock-coder, are typed 422s carrying `offered`
#                     before anything is written
#   pick-real         the model pick and the reasoning level on a REAL adam agent          xtask: e2e pick-real
#                     (ADR 0086): the chat's card lists model-pick/v1 with the two aliases
#                     of dev/model-profiles.json (MODEL_ALIASES_FILE) and reasoning/v1
#                     with the levels and the default that same file declares; GET
#                     listAgents carries both; a message naming none is answered by the
#                     chat's own model, the thread's default is answered by its alias, a
#                     message's pick wins over the thread's, and an alias the card does not
#                     offer is a 422 with the offered list and nothing sent; a run at `high`
#                     reaches the model with `reasoning_effort: high`, the thread's default
#                     level reaches it too, and a level the card does not offer is a 422
#                     `reasoning_not_offered` with nothing written
#   locale-real       the interface language on a REAL adam agent (ADR 0069): the chat's   xtask: e2e locale-real
#                     card lists locale/v1 with the deployment's tag (DEFAULT_LOCALE of
#                     compose.yaml), a message naming de-DE reaches the model as one more turn
#                     after the history and never in `system`, a thread that names none gets no
#                     line, and a tag for the researcher (whose card lists nothing) changes nothing;
#                     the run body is the web's own (web/scripts/run-forwarded-props.mjs), which puts an
#                     interface tag under vymalo.locale and refuses one it would not send, and
#                     getConfig carries ui.languages, the list the web's picker offers (ANR-957)
#   commands          commands/v1 on the REAL coder (ADR 0079): the capabilities            xtask: e2e commands
#                     of adam list the folder's three commands, chat lists none, the
#                     coder's first model request holds `/explain acme/app` expanded,
#                     and `//explain acme/app` reaches it as the literal text
#   locale            the interface locale (ADR 0085): mock-locale (a WireMock agent    xtask: e2e locale
#                     that lists locale/v1) is sent the tag a message names, with the
#                     extension activated and the tag in its metadata, and answers in it;
#                     a message that names none activates nothing and carries no member;
#                     a string that is not a BCP 47 tag is 400 and writes nothing; the
#                     plain agent, whose card does not list it, gets the plain message;
#                     and nothing of the tag is in the log or in the AG-UI stream
#   child-sessions    child sessions (ADR 0072): mock-sessions (a WireMock agent that  child-sessions-e2e.sh
#                     lists child-sessions/v1) opens a session of its helper `planner`
#                     and ends before it does; the helper is a child thread, nested
#                     under the parent, whose log is its round (read by task, nothing
#                     sent for it); the parent's log says it opened, then reported and
#                     closed, once each; the child's tokens are logged `counted: false`
#                     and getMyUsage counts the parent's totals (the helper's
#                     tokens in them) once; the AG-UI stream has the subagent `planner`
#                     and the vymalo.session card; the agent was asked with the
#                     extension activated on every call, and for nothing for the child
#   title             a thread is titled by the orchestrator's model after the        xtask: e2e title
#                     agent's first reply; none or a failing model keeps the first
#                     words; a person's rename is final
#   description       a finished job gets the thread a description from its own       xtask: e2e description
#                     model at its own endpoint (guidance from the configuration, the
#                     core's form, data clause and language line around it); NONE or a
#                     failing model leaves none; a person's description (or clearing it)
#                     is final and a fork has it; getConfig
#   fork              a finished thread is forked through the API; the first message  xtask: e2e fork
#                     of the fork reaches the agent with the conversation it continues
#                     in front of it (read from the mock agent's request journal),
#                     the next one does not, and the parent's own message is plain
#   rail              the person's own list of threads (ADR 0042): pin, order, archive  xtask: e2e rail
#                     and eject over the API: the pinned come first in `order=rail`, a
#                     thread is put on top, before or after another, an archived one
#                     is left out and brought back where it was, a fork is nested under
#                     its parent and ejected on request; none of it is in the log, and
#                     another person's request is a 404
#   search            a person searches their own threads (ADR 0068): `POST              xtask: e2e search
#                     searchThreads` finds a thread by a word of its title, its
#                     description or a message, by a prefix, with accents folded and the
#                     agent's final answer included; every term in one document; a
#                     title ranks first; archived threads are in by default and out when
#                     asked; a fork's copied messages are its parent's; another person
#                     (the administrator) finds none of it; text that looks like SQL is
#                     words; the refusals carry their codes; a deleted thread is gone at
#                     once; no word of a query is in the orchestrator's log
#   schedules         a person's schedules (issue #414): `createSchedule` with `at`     xtask: e2e schedules
#                     a few seconds ahead fires once in a new thread (origin
#                     `schedule`, the agent replies), a cron one stays armed; the
#                     refusals are 422 with a code and the field; another person sees
#                     and deletes nothing
#   team              a team chat (ADR 0074, docs/guides/run-a-team-chat-locally.md):   xtask: e2e team
#                     a preset of three mock members; the chat is the lead's; two
#                     hand-offs and a checkpoint the person answers; the log and the
#                     AG-UI frames say which member ran and spoke at each step
#   team-lead         the lead of a team reads its thread (ADR 0074,                  xtask: e2e team-lead
#                     docs/api/team-reading-v1.md): `team-lead`, a folder agent on a
#                     scripted model, calls `read_thread` 30 times (60 step events),
#                     then asks for the summary, which the orchestrator writes once
#                     (`team_summary`) from the description model
#   agent-schedules   a schedule the agent keeps (schedules/v1): mock-schedules lists    xtask: e2e agent-schedules
#                     the extension, so `createSchedule` makes it at the agent
#                     (`source: agent`); `source: orchestrator` is honoured; a firing
#                     the agent ran comes back as a task and lands in the thread
#                     (origin `schedule`, the agent's answer) with no new message to
#                     the agent; delete removes it
#   prompts           a person's prompt library (ADR 0070): `createPrompt` saves a      xtask: e2e prompts
#                     prompt with variables that are questions of the UI catalog (a
#                     select and a scale), lists summaries without bodies, renders the
#                     text on the server from the answers (the option's label, nothing
#                     sent) and refuses what the contract says (an undeclared or an
#                     unused variable, spaces in a reference, an images question, a
#                     stale revision); the owner shares it with a role (`prompts.share`,
#                     held by the role `prompt-sharer` only): that role lists, reads and
#                     renders it, never sees who wrote it and cannot change it, and a
#                     person outside the audience, the administrator included, gets 404;
#                     the same library over /mcp (prompts/list and prompts/get as the
#                     dev token's person, nobody else's prompt in the list);
#                     a person without the permission is 403 for sharing and can still
#                     unshare; the limit of 100; a delete with a stale revision is 409;
#                     no word of a prompt is in the orchestrator's log
#   prompt-envelope   the person's signed prompt (ADR 0123): a token whose azp is      xtask: e2e prompt-envelope
#                     dev-signing, the one client auth.signingClients names, signs a run
#                     with a COSE envelope in Prompt-User-Signature; mock-coder (whose
#                     card lists prompt-statement/v1) is sent {user, binding}: the
#                     envelope byte for byte and the CBOR preimage of the p it signed;
#                     neither is in an export or a frame; no envelope, an envelope over
#                     other words and the old metadata carrier are a 403
#                     prompt_signature_invalid with nothing written or sent; a token
#                     whose azp is dev-chat is never refused, and an envelope that does
#                     not cover its run is dropped, never sent without its binding
#   delete            deleting a thread erases it (ADR 0043): a thread that works is   xtask: e2e delete
#                     refused (409 thread_active), a cancelled one is deleted (204);
#                     another person's delete is a 404 that changes nothing; the owner's
#                     erases the thread with its files (the volume), its link (404 at
#                     once) and keeps a fork whole, with its own copy of the files; a
#                     second delete is 404; a model's late reply for a deleted thread
#                     is dropped and counted (needs docker: it reads the artifact volume)
#   account           deleting an account erases the person (ADR 0098, issue 294): a    xtask: e2e account
#                     person without account.delete is 403, another person's account is
#                     404, a wrong confirmation is 400 and a thread that works is 409
#                     account_busy, each touching nothing; the erase removes the threads
#                     (404 at once), their files (the volume), the share link, the MCP
#                     servers with their sealed secrets and every row of the database,
#                     says what it cannot erase, a second call is 404, another person's
#                     data is untouched, and no secret is in an answer or the log
#                     (needs docker: it reads the artifact volume and the database)
#   share             sharing a thread by a revocable link (ADR 0040) through the real   share-e2e.sh
#                     edge: the owner shares as internal, a second signed-in user reads it
#                     (no owner, no e-mail, step input and output) and every write by them
#                     is refused; a new link kills the old one; revoking is a 404 and ends
#                     an open stream; the cap `public` (the orchestrator restarted on a
#                     copy of its file, put back after) lets an anonymous curl read the
#                     thread with no e-mail and no step input or output, and a fork of it
#                     is private; the cap back at internal makes the public link a 404; the
#                     edge sends / and /threads/x to sign in and answers 401 for the API and
#                     anything wider than the public link (needs docker compose: it restarts
#                     the orchestrator, twice)
#   registry          the platform's agent registry (mock-registry): its agent is     registry-e2e.sh
#                     listed after dev/agents.yaml's with the releases of its own card,
#                     an agent added to it shows up with no restart, a registry that
#                     is down leaves the static agents and says so (503 for its agents),
#                     and an agent's audience decides who sees it: dev, the holder of a
#                     role value and admin are listed different agents, and a hidden one
#                     is answered as one that does not exist (ADR 0045)
#   rbac              who may do what: the mock issuer signs four users in behind     xtask: e2e rbac
#                     oauth2-proxy, getMe says what each one's roles grant, a user
#                     sees only their own threads, an administrator too: nobody lists
#                     (?owner= is 400) or reads another's thread (404, ADR 0039), a token for
#                     another audience is 401, `chat-only` is refused the coder (403)
#                     and is listed only the chat
#   user-tools        the MCP servers people add themselves (ADR 0046): a person who   user-tools-e2e.sh
#                     holds `tools.user.add` (the role `tool-maker`; no other does) adds a
#                     server that wants nothing, one with a bearer token and one with an API
#                     key in a header, lists, renames, re-keys and moves them (a new URL
#                     revokes the credential), and deletes them; a stale revision is 409, the
#                     ninth server 409, a URL the guard refuses 400 with its public reason,
#                     another person's server a 404, a user without the permission 403; the
#                     secrets are sealed in Postgres and are in no response and no log (the
#                     last two checks need docker compose). Needs no agent
#   user-tools-relay  an agent calls a person's own MCP server (ADR 0046): the        user-tools-relay-e2e.sh
#                     tool-maker adds "My search" (a bearer token made up for the run, which
#                     the stack holds only as a prefix), attaches it to a chat, and the chat's
#                     scripted model calls `<u-id>__web_search`, a name it reads from the
#                     request: ONE step with the icon `mcp-server:<u-id>` and the server's
#                     name as its label, the mock sent exactly that token (its SHA-256) and
#                     none of the deployment's header, and the token is in no answer, no
#                     export, no frame, no model request, no journal and no log; another
#                     person naming the id is 422; the same person with the role taken away
#                     (OIDC_ROLES=user) has the server detached in the commit of their next
#                     message, and the permission back lets a PUT attach it and a message call
#                     it; a detach answers without the tool; a name that a `*.` entry admits
#                     and that resolves into the cluster is accepted, attached and refused at
#                     the connection, with nothing sent to the mock under it (the
#                     orchestrator's log says `private-address`; that check, and the search of
#                     the logs for secrets, need docker compose: skipped without it, a failure
#                     in CI or with REQUIRE_DOCKER=1); a wrong key answers 401, the
#                     definition becomes `needs_reauth`, attaching it is 422
#                     `tool_server_needs_auth`, and a new key makes it work with the new token
#   notify            a push notification, end to end (ADR 0077, issue #384 slice N8):  notify-e2e.sh
#                     a person registers two devices (test keypairs) at the mock push
#                     service (dev/mock-push, https with the stack's own CA, let through
#                     the egress guard of ADR 0046 by the test-only allowance of
#                     `push.webPush`, which refuses every other private host); a thread
#                     that asks while the person is away pushes `needs_you` to each
#                     device: the mock verifies the VAPID token and the aes128gcm body,
#                     decrypts it and finds exactly {v, id, kind, thread, count};
#                     `getNotification` answers the same; a device that holds the thread's
#                     connect stream open gets no push while the other device does; a
#                     thread that ends pushes `done` or `pull_request`, once per kind; the log has
#                     the warning of the allowance and no endpoint, key or payload
#   windows           the window tools (ADR 0092, slice 3): the chat's scripted model     windows-e2e.sh
#                     opens a window, looks at it and closes it through the tools the
#                     orchestrator serves on the thread's endpoint, on the FAKE adapter
#                     (a build with the Cargo feature `window-fake`, which the stack's
#                     compose file and CI build): getConfig says `windows` with
#                     the adapter `fake`, the model was offered the four tools, the
#                     result of window_open names a window and a frame handed over by
#                     reference, window_look and window_close name that same window, and
#                     window_close answers closed; no frame reaches the model as bytes
#   coder             chat -> coder -> branch -> mock-ci -> green -> pull request   coder-e2e.sh
#                     (the work as a tree of steps, the answer shown as it is written)
#   workspace         the coder needs no repository to start: a scratch project, a      workspace-e2e.sh
#                     repository it creates only after the person says yes (and none
#                     after no), a second repository that joins the workspace only
#                     after yes; each question is a form from the web's catalog, one
#                     action answers it; the gate, the CI card and the pull request
#                     are those of the repository the work reached
#   artifact          the coder makes three files (an SVG with a script in it, a PNG, a   artifact-e2e.sh
#                     JSON report) and shares them with `share_file`; the orchestrator
#                     keeps them in its artifact store and the log holds only the
#                     references (`vymalo.artifact`, href and sha256); the surface that
#                     places two of them as `Image`s comes after the files; the API
#                     serves the bytes (right type, nosniff, sandbox CSP, the SVG
#                     sanitized, a download the original) to the owner and 404s
#                     another user, another thread and a wrong hash
#   verify            red once -> rework -> green; red always -> failed; the gate    xtask: e2e verify
#                     cannot be weakened by a run
#   verifier          the verifier finds fault -> rework -> the verifier passes      xtask: e2e verifier
#   mcp               an MCP client starts a job and follows it, with progress       mcp-e2e.sh
#   ci                a signed CI report sends the agent back, then ends the job     xtask: e2e ci
#   folder            the coder restarted on a copy of its agent folder with another  agent-folder-e2e.sh
#                     name says that name, then on its own folder says its own again
#
# `ci` passes once per database (a commit belongs to the first job that pushed it): on a second run it is
# SKIPPED, not failed, and the summary says how to reset (`docker compose --profile app down -v`).
# `usage-ledger` counts exactly its own two tasks of a user no other scenario uses, and the ledger is durable: on a second run on the same database it is
# SKIPPED too, with the same reset (its child round, which counts a difference, has run and passed by then).
# `sub` moves every owner of the database to the `sub`, so it too passes once per database and is SKIPPED on a second run.
# `folder` restarts the coder (it runs last, and puts the coder back on its folder when it ends) and needs
# `docker compose` on the machine that runs the stack: without it, it is SKIPPED too.
# `share` restarts the orchestrator, and only it, twice: once on a copy of dev/orchestrator.yaml whose `sharing.mode` says `public`, once on the stack's
# own file again (also when it fails or is interrupted); it needs `docker compose` too and is SKIPPED without it. A stack it was killed on, at `public`, is
# put back with `docker compose --profile app up -d --no-build --no-deps orchestrator`.
# The split roles (dev/split-e2e.sh) need another shape of the stack and are not part of this list; neither
# is dev/browser-auth-e2e.sh (the web's own sign-in, ADR 0054), which needs the stack WITH -f dev/compose.browser-auth.yaml (dev/README.md, "Tokens in the browser"),
# nor dev/chat-browser-e2e.sh (the chat's browser sub-agent, ADR 0057), which needs the stack WITH -f dev/compose.chat-browser.yaml (dev/README.md, "The browser agent").
# Nor is dev/kagent-e2e.sh: it needs a kind cluster with kagent and Agent Substrate (cargo xtask cluster kagent-up) and the stack WITH -f dev/compose.kagent.yaml
# (dev/README.md, "kagent"; CI runs it in .github/workflows/kagent-e2e.yml).
#
# Each script's output goes to a file, and only the tail of a failing one is printed; the file is kept in
# $LOG_DIR (default: a fresh directory under ${TMPDIR:-/tmp}) and named in the summary. Environment that the
# scripts read (BASE_URL, EDGE_PORT, AUTH_EMAIL, MOCK_OIDC_PORT, TIMEOUT, GITHUB_AUTH, ...) is passed through unchanged. Every script gets
# its identity from the mock issuer (dev/auth-header.sh). (GITHUB_AUTH=app
# says the stack runs the coder as a GitHub App, `-f dev/compose.github-app.yaml`; `folder` restarts the coder WITHOUT that override, so
# run `folder` on the default stack.)
#
# Exit status: 0 when no scenario failed (a skip is not a failure), 1 when one did, 2 on a usage error or
# when the stack is not there. Needs curl, jq, git and openssl, cargo for the `xtask:` scenarios (and docker compose, to print logs, for `delete`, which reads the
# artifact volume and the metrics through it, and for `share`, which restarts the orchestrator).
set -eu

here=$(cd "$(dirname "$0")" && pwd)
base=${BASE_URL:-http://127.0.0.1:${EDGE_PORT:-8080}}
base=${base%/}
# shellcheck disable=SC1091
. "$here/lib/rpc.sh"
export BASE_URL="$base"

all="greeting agents questions cards tools steer reasoning mentions browser usage usage-ledger tier tier-real person pick pick-real commands locale locale-real child-sessions team team-lead title description suggestions fork rail search prompts prompt-envelope schedules agent-schedules delete account share sub registry rbac user-tools user-tools-relay notify windows coder workspace artifact verify verifier mcp ci folder"
# shellcheck disable=SC2086 # the list is words on purpose
[ "$#" -gt 0 ] || set -- $all
for s in "$@"; do
  case " $all " in
    *" $s "*) ;;
    *) echo "unknown scenario '$s'; choose from: $all" >&2; exit 2 ;;
  esac
done

for tool in curl jq git openssl; do
  command -v "$tool" >/dev/null 2>&1 || { echo "$tool is required and was not found" >&2; exit 2; }
done

# --- is the stack there? ---------------------------------------------------------------------------------
if ! curl -fsS --max-time 10 "$base/readyz" >/dev/null 2>&1; then
  cat >&2 <<EOF
Nothing answers at $base/readyz. Start the stack first (the first build takes several minutes, and the
coder image is about 2.9 GB):

  docker compose --profile app up -d --build --wait

or point BASE_URL (or EDGE_PORT) at the edge you started. See dev/README.md, "Test it locally".
EOF
  exit 2
fi
# id_header is read by dev/lib/rpc.sh, which shellcheck does not follow
# shellcheck disable=SC2034
if ! id_header=$(sh "$here/auth-header.sh" "${AUTH_EMAIL:-dev@example.com}"); then
  echo "no token from the mock issuer: is the stack up with the mock-oidc service (docker compose --profile app up -d --build --wait)? See dev/README.md, \"Sign in\"." >&2
  exit 2
fi
agents=$(rpc -t 30 listAgents 2>/dev/null | jq -r '[.[].id] | join(" ")' 2>/dev/null || true)
echo "stack: $base, agents: ${agents:-none}"
for s in "$@"; do
  case $s in
    greeting | questions | coder | workspace | folder)
      case " $agents " in
        *" adam "*) ;;
        *) echo "scenario $s needs the agent 'adam', which listAgents does not list: is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
      esac ;;
    rbac)
      for a in adam chat researcher; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario rbac needs the agents adam, chat and researcher; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml, and the roles of dev/orchestrator.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    fork | rail | notify)
      case " $agents " in
        *" mock-coder "*) ;;
        *) echo "scenario $s needs the agent 'mock-coder', which listAgents does not list (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
      esac ;;
    search)
      for a in mock-coder chat; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario search needs the agents mock-coder and chat; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    artifact | delete)
      for a in coder-share chat; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario $s needs the agents coder-share and chat; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    steer | suggestions)
      case " $agents " in
        *" chat "*) ;;
        *) echo "scenario $s needs the agent 'chat', which listAgents does not list (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
      esac ;;
    reasoning)
      case " $agents " in
        *" chat "*) ;;
        *) echo "scenario reasoning needs the agent 'chat', which listAgents does not list (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
      esac ;;
    windows)
      case " $agents " in
        *" chat "*) ;;
        *) echo "scenario windows needs the agent 'chat', which listAgents does not list (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
      esac ;;
    user-tools-relay)
      case " $agents " in
        *" chat "*) ;;
        *) echo "scenario user-tools-relay needs the agent 'chat', which listAgents does not list (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
      esac ;;
    mentions)
      for a in chat mock-researcher mock-browser mock-coder; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario mentions needs the agents chat, mock-researcher, mock-browser and mock-coder; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    browser)
      for a in chat browser; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario browser needs the agents chat and browser; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    usage-ledger)
      for a in mock-usage mock-sessions; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario usage-ledger needs the agents mock-usage and mock-sessions; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    usage)
      for a in mock-usage mock-coder; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario usage needs the agents mock-usage and mock-coder; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    tier)
      for a in mock-tiered mock-coder; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario tier needs the agents mock-tiered and mock-coder; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    tier-real)
      case " $agents " in
        *" coder-share "*) ;;
        *) echo "scenario tier-real needs the agent 'coder-share', which listAgents does not list (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
      esac ;;
    person)
      case " $agents " in
        *" coder-person "*) ;;
        *) echo "scenario person needs the agent 'coder-person', which listAgents does not list (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
      esac ;;
    pick)
      for a in mock-pick mock-coder; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario pick needs the agents mock-pick and mock-coder; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    pick-real)
      for a in chat researcher; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario pick-real needs the agents chat and researcher; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    commands)
      for a in adam chat; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario commands needs the agents adam and chat; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    locale-real)
      for a in chat researcher; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario locale-real needs the agents chat and researcher; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    locale)
      for a in mock-locale mock-coder; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario locale needs the agents mock-locale and mock-coder; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    child-sessions)
      case " $agents " in
        *" mock-sessions "*) ;;
        *) echo "scenario child-sessions needs the agent 'mock-sessions', which listAgents does not list (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
      esac ;;
    team)
      for a in mock-team-planner mock-team-writer mock-team-reviewer; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario team needs the agents mock-team-planner, mock-team-writer and mock-team-reviewer; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    team-lead)
      for a in team-lead mock-team-writer; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario team-lead needs the agents team-lead and mock-team-writer; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    agent-schedules)
      case " $agents " in
        *" mock-schedules "*) ;;
        *) echo "scenario agent-schedules needs the agent 'mock-schedules', which listAgents does not list (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
      esac ;;
    tools)
      for a in chat mock-coder; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario tools needs the agents chat and mock-coder; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
    prompt-envelope)
      case " $agents " in
        *" mock-coder "*) ;;
        *) echo "scenario prompt-envelope needs the agent 'mock-coder', which listAgents does not list (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
      esac ;;
    cards | share)
      case " $agents " in
        *" researcher "*) ;;
        *) echo "scenario $s needs the agent 'researcher', which listAgents does not list (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
      esac ;;
    agents)
      for a in adam chat researcher; do
        case " $agents " in
          *" $a "*) ;;
          *) echo "scenario agents needs the agents adam, chat and researcher; listAgents does not list '$a' (it lists: ${agents:-none}): is this the app profile of compose.yaml, with dev/agents.yaml?" >&2; exit 2 ;;
        esac
      done ;;
  esac
done

log_dir=${LOG_DIR:-$(mktemp -d "${TMPDIR:-/tmp}/e2e-all.XXXXXX")}
mkdir -p "$log_dir"
summary=$(mktemp)
trap 'rm -f "$summary"' EXIT

passed=0
failed=0
skipped=0

# run NAME COMMAND...: runs one scenario, records its result in $summary.
run() {
  name=$1
  shift
  log=$log_dir/$name.log
  printf '== %s\n' "$name"
  started=$(date +%s)
  if [ "${VERBOSE:-}" = 1 ]; then
    # `tee` would hide the script's status, so the status goes through a file.
    { rc=0; "$@" 2>&1 || rc=$?; echo "$rc" >"$log.rc"; } | tee "$log"
    rc=$(cat "$log.rc")
  else
    rc=0
    "$@" >"$log" 2>&1 || rc=$?
  fi
  took=$(($(date +%s) - started))
  case $rc in
    0)
      passed=$((passed + 1))
      printf 'ok    %-18s %4ss\n' "$name" "$took" | tee -a "$summary" ;;
    77)
      skipped=$((skipped + 1))
      printf 'SKIP  %-18s %4ss  (%s)\n' "$name" "$took" "$(sed -n 's/^SKIP  *//p' "$log" | head -n 1 | cut -c1-100)" | tee -a "$summary"
      sed -n 's/^      //p' "$log" | head -n 2 | sed 's/^/      /' ;;
    *)
      failed=$((failed + 1))
      printf 'FAIL  %-18s %4ss  log: %s\n' "$name" "$took" "$log" | tee -a "$summary"
      if [ "${VERBOSE:-}" != 1 ]; then
        echo "  --- the last lines of its output"
        tail -n 25 "$log" | sed 's/^/  | /'
      fi ;;
  esac
}

# xtask_e2e NAME: a scenario that is a job of the xtask. cargo finds its alias from the repository root.
# shellcheck disable=SC2317,SC2329 # called through run; SC2329 is the newer number of the same warning
xtask_e2e() { (cd "$here/.." && cargo xtask dev e2e "$1"); }

for s in "$@"; do
  case $s in
    greeting) run greeting xtask_e2e greeting ;;
    agents) run agents sh "$here/agents-e2e.sh" ;;
    questions) run questions xtask_e2e questions ;;
    cards) run cards sh "$here/cards-e2e.sh" ;;
    tools) run tools sh "$here/tools-e2e.sh" ;;
    steer) run steer xtask_e2e steer ;;
    reasoning) run reasoning xtask_e2e reasoning ;;
    mentions) run mentions sh "$here/mentions-e2e.sh" ;;
    browser) run browser sh "$here/browser-e2e.sh" ;;
    usage) run usage xtask_e2e usage ;;
    usage-ledger) run usage-ledger sh "$here/usage-ledger-e2e.sh" ;;
    tier) run tier xtask_e2e tier ;;
    tier-real) run tier-real xtask_e2e tier-real ;;
    person) run person xtask_e2e person ;;
    pick) run pick xtask_e2e pick ;;
    pick-real) run pick-real xtask_e2e pick-real ;;
    commands) run commands xtask_e2e commands ;;
    locale) run locale xtask_e2e locale ;;
    locale-real) run locale-real xtask_e2e locale-real ;;
    child-sessions) run child-sessions sh "$here/child-sessions-e2e.sh" ;;
    team) run team xtask_e2e team ;;
    team-lead) run team-lead xtask_e2e team-lead ;;
    title) run title xtask_e2e title ;;
    description) run description xtask_e2e description ;;
    suggestions) run suggestions xtask_e2e suggestions ;;
    fork) run fork xtask_e2e fork ;;
    rail) run rail xtask_e2e rail ;;
    search) run search xtask_e2e search ;;
    prompts) run prompts xtask_e2e prompts ;;
    schedules) run schedules xtask_e2e schedules ;;
    agent-schedules) run agent-schedules xtask_e2e agent-schedules ;;
    prompt-envelope) run prompt-envelope xtask_e2e prompt-envelope ;;
    delete) run delete xtask_e2e delete ;;
    account) run account xtask_e2e account ;;
    share) run share sh "$here/share-e2e.sh" ;;
    sub) run sub xtask_e2e sub ;;
    registry) run registry sh "$here/registry-e2e.sh" ;;
    rbac) run rbac xtask_e2e rbac ;;
    user-tools) run user-tools sh "$here/user-tools-e2e.sh" ;;
    user-tools-relay) run user-tools-relay sh "$here/user-tools-relay-e2e.sh" ;;
    notify) run notify sh "$here/notify-e2e.sh" ;;
    windows) run windows sh "$here/windows-e2e.sh" ;;
    coder) run coder sh "$here/coder-e2e.sh" ;;
    workspace) run workspace sh "$here/workspace-e2e.sh" ;;
    artifact) run artifact sh "$here/artifact-e2e.sh" ;;
    verify) run verify xtask_e2e verify ;;
    verifier) run verifier xtask_e2e verifier ;;
    mcp) run mcp sh "$here/mcp-e2e.sh" ;;
    ci) run ci xtask_e2e ci ;;
    folder) run folder sh "$here/agent-folder-e2e.sh" ;;
  esac
done

echo
echo "== summary ($base)"
cat "$summary"
echo "$passed passed, $failed failed, $skipped skipped; logs in $log_dir"
if grep -Eq '^SKIP  (ci|usage-ledger|sub) ' "$summary"; then
  echo "ci, usage-ledger or sub passed in an earlier run of this database; to run it again from scratch:"
  echo "  docker compose --profile app down -v && docker compose --profile app up -d --build --wait"
fi
if [ "$failed" -gt 0 ]; then
  echo "the logs of the stack: docker compose --profile app logs --no-color --tail 100 orchestrator mock-ci adam chat researcher browser browser-obscura"
  exit 1
fi
exit 0
