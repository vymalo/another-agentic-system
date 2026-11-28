# Scenarios — what each `dev/*-e2e.sh` asserts

For agents. The page for people is [`dev/README.md`](../../dev/README.md) ("Run the scenarios"), and the index
that points here is [`CLAUDE.md`](../../CLAUDE.md). This page is not published: the site builds from `docs/` only.

One script per scenario, each asserting the chain end to end against the local stack — the compose services,
the mock agents, the mocks and the edge. What each asserts, script by script, in the words the agent index used to
carry, is below; the commands, the ports and the services are in `dev/README.md`.

```sh
dev/e2e-all.sh                 # every scenario, one after the other, then a summary
dev/e2e-all.sh verify mcp      # only these
```

CI runs them in `coder-e2e.yml` (`kagent-e2e.yml` for the two kagent jobs). A scenario that needs docker
reads the artifact volume or the orchestrator's log with `docker compose`; one that needs a kind cluster says so.
A scenario that is `unrun until CI has run it` was written where no docker was available: its green is CI's claim,
not a local one.

## Chat and agents

- `greeting-e2e.sh` — "hi" gets the coder's greeting
- `agents-e2e.sh` — three agents, each answers in its role, the researcher's search a step with its input and output
- `choices-e2e.sh` — the coder asks with a form drawn from the web's UI catalog, one action answers it
- `cards-e2e.sh` — the researcher answers with one surface of cards and a graph
- `tools-e2e.sh` — a web search attached to a chat: `GET /api/tool-servers` lists it with its icon, the chat's model calls the relayed tool and the call is one step with `icon: mcp-server:websearch`, its input and output, the search is sent the configured bearer and header and no secret is in the export or frames, and after a detach the chat answers "No web search attached"
- `steer-e2e.sh` — a message sent while an agent works, the chat on a model that takes 20 s: Send is read by the running task, whose next model request ends with it, in one job; Stop & send ends the task `canceled` within 5 s and job 2 continues it; the script `[mock:slow]` is ours
- `mentions-e2e.sh` — the owner's football sentence mentioning `@researcher @browser @coder`: a mention of an unknown agent is 422 and writes nothing; the chat's model, the script `[mock:football]` of `mock-persona`, calls `ask_agent` on `mock-researcher`, `mock-browser` and `mock-coder`, WireMock agents, in order: three `ask_started` by `main`, each `ask_finished` completed, each agent sent only its own request, the final message names the three answers and the AG-UI stream has `SUBAGENT_STARTED` `sub-ask-1..3` under the chat's run; the asked agents are mocks, so no child step under an `ask-<n>` is asserted, the script's header says why
- `browser-e2e.sh` — the browser agent, ADR 0057: `browser`, a folder served by `adam-agent` with obscura, a headless browser with an MCP server, as its sidecar in one network namespace (`browser-obscura` holds it; `--allow-private-network` in dev only), on a scripted `mock-browse`; a person mentions `@browser` to the chat, whose `[mock:browse]` script asks it with `ask_agent`; it resets, opens `browser-site` (`dev/browser-site/`, Caddy), reads it and takes a screenshot, and the answers hold words only that page has; obscura refuses a request without its bearer; the folder is the chart's `deploy/chart/files/browser/`
- `chat-browser-e2e.sh` — needs `dev/compose.chat-browser.yaml`, an override that gives the chat agent the browser as a remote sub-agent with `files: true`: the chat's scripted model asks the browser, the browser's calls obscura's screenshot tool, and the screenshot is an `artifact` of the chat thread's run

## Usage and the usage ledger

- `usage-e2e.sh` — token usage, ADR 0056: `mock-usage`, a WireMock agent of ours, `dev/wiremock/usage/`, that lists `usage/v1`, reports three model calls, one under a sub-agent step and one said twice, and keeps its totals on the task: three `model_usage` attributed to the agent or the step, a `model_usage_total` read with `GetTask` and carrying the task's `sandbox` (the time a run's commands used in a pod, adam-rs ADR 0043, ADR 0056 amended 2026-10-27), the AG-UI `vymalo.usage`, `vymalo.usage_total` (with the sandbox) and `RUN_FINISHED.usage` (the tokens alone); `mock-coder`, whose card does not list it, is asked for none and its thread has none
- `usage-ledger-e2e.sh` — the usage ledger of the people, ADR 0065: two threads of `mock-usage` by `usage-ledger@example.com`, a user of `mock-oidc/users.json` that no other scenario uses; `GET /api/me/usage` answers `tasks: 2`, per model the sum of the two tasks' totals priced by the `usage` table of `dev/orchestrator.yaml` (`glm-5.3` priced, `glm-5.3-mini` left unpriced: `price: null`, `complete: false`, named), the sandbox priced and a total that is the sum of the priced lines, the expected amounts constants computed by hand in the script; another user reads an empty complete month and `?owner=` is 400; a bad month is 400 and no token 401; one thread is deleted and the answer is the same, with nothing of the threads in it; skipped on a second run on the same database

## The access tier

- `tier-e2e.sh` — the access tier, ADR 0061: `mock-tiered`, a WireMock agent of ours, `dev/wiremock/tiered/`, whose card lists `access-tier/v1` with the four tiers and the default `auto`; the capabilities document says them, a message that names a tier is logged with it, sent with the extension activated and the tier in its metadata, its echo is logged on `agent_status`, each message names its own tier and one that names none activates nothing; a word that is not a tier is 400 and a tier for `mock-coder`, whose card does not list it, is 422 with nothing written
- `tier-real-e2e.sh` — the access tier on the real coder, `coder-share`: its capabilities list `plan`, `edits` and `auto` up to its `MAX_ACCESS_TIER` (unset: `auto`); the scripted model `[mock:tier]`, `dev/wiremock/coder-tier/` ours, makes the same `start_scratch` and `write_file` whatever the tier, and a message at `plan` has them withheld and refused by the coder, its result *needs the edits access tier* in the model's next request, while at `edits` nothing is refused; the echo is logged on `agent_status`; `bypass`, above the cap, is a 422 with no thread; unrun until CI has run it

## Child sessions

- `child-sessions-e2e.sh` — child sessions, ADR 0072: `mock-sessions`, a WireMock agent of ours, `dev/wiremock/sessions/`, whose card lists `child-sessions/v1` and which serves it as adam does: the first `Task` says its sessions, the event `opened` comes while the parent works, the parent ends while the helper still works, and the round, held 2.5 s, is served by `SubscribeToTask` and `GetTask` to a request that activates the extension (and refused with `InvalidParams` to another) and reports and closes the session by its own object; the helper is exactly one child thread (`childOf`, `nestedUnder`, in the person's list) whose log is the round alone, read by task, the agent got exactly `SendStreamingMessage` once, `GetTask` and `SubscribeToTask` (nothing sent for the child), the parent's log has `child_session_opened`, `child_session_reported` and `child_session_closed` once each, the helper's usage is `counted: false` and `GET /api/me/usage` counts the parent's totals once, exact per model (the difference of the month of `child-sessions@example.com`, a user no other scenario uses, so it runs again on the same database), and the AG-UI stream has the `planner` subagent with `vymalo.childThread`, the `vymalo.session` card and, in the child's, the `vymalo.job` card with the round

## Commands

- `commands-e2e.sh` — commands/v1 on the real coder, ADR 0079: the capabilities document of `adam` lists the folder's `explain`, `fix-checks` and `review`, `chat` lists none, a message `/explain acme/app [mock:commands] <nonce>` (the stub `dev/wiremock/coder-commands`, ours, one plain answer) is logged as typed and reaches the coder's model expanded, the oldest journal request of `mock-openai` with the nonce, and `//explain` as the literal text; the A2A text the orchestrator sends is not asserted; unrun until CI has run it

## A thread: title, description, fork, rail, search, prompts, delete, share

- `title-e2e.sh` — a thread is titled by the orchestrator's own model after the agent's first reply; a person's rename is final
- `description-e2e.sh` — a finished job gets the thread a description from a model of its own at an endpoint of its own, with the configured guidance; a person's description is final and a fork has it
- `fork-e2e.sh` — a finished thread is forked through the API; the fork's first message reaches the agent with the conversation it continues in front of it, read from the mock agent's request journal
- `rail-e2e.sh` — the person's own list of threads, ADR 0042: pin, order, archive and eject over `PATCH /api/threads/{id}/rail`, a fork nested under its parent, none of it in the log
- `search-e2e.sh` — a person searches their own threads, ADR 0068: `search@example.com`, three threads of `mock-coder` with words made up for the run, found by `POST /api/search/threads` by a word, a prefix and with accents folded, the agent's final answer included, a title ranks first, archived in by default and out when asked, a fork's copied messages are its parent's, the administrator finds none of it, text that looks like SQL is words, the refusals carry their codes, a deleted thread is gone at once, and no word of a query is in the orchestrator's log; unrun until CI has run it
- `prompts-e2e.sh` — a person's prompt library, ADR 0070: `prompts@example.com`, the role `prompt-sharer`, saves a prompt with a select and a scale, lists summaries, renders it on the server (the option's label, nothing sent) and is refused what the contract refuses, shares it with `prompt-team`, whose person reads and renders it, never learns the author and gets 404 for a write, a person outside the audience and `admin` get 404, a person without `prompts.share` is 403 for a share and can still unshare, the limit of 100, a stale delete is 409, and no word of a prompt is in the orchestrator's log; needs no agent; unrun until CI has run it
- `delete-e2e.sh` — deleting a thread erases it, ADR 0043: a thread that works is refused with 409 `thread_active`; the owner's delete erases the thread, its files from the artifact volume and its link, keeps a fork whole and is a 404 for anybody else and the second time; a model's late reply for a deleted thread is dropped and counted; needs docker, it reads the volume
- `share-e2e.sh` — sharing a thread by a revocable link through the real edge, ADR 0040: at the cap `internal` another signed-in user reads the link and every write by them is refused, a new link kills the old one, revoking is a 404 and ends an open stream; the script then restarts the orchestrator, only it, on a copy of its file that says `public` and puts it back: an anonymous `curl` reads the link with no e-mail and no step input or output, a fork is private, and the cap `internal` makes a public link a 404; `/` and `/threads/x` still go to sign-in and `/api/threads` is 401, so the edge lets through the public link and nothing wider; needs docker compose

## Platform and access

- `registry-e2e.sh` — the platform's registry: its agent is listed after the static ones with the releases of its own card, an agent added shows up with no restart, a registry that is down leaves the static agents and the UI says so, and an agent's `audience` decides who sees it, ADR 0045: `dev` does not see `platform-restricted`, the no-audience agent or the malformed one, `holder@example.com` sees the restricted one and `admin` all four, and a hidden agent is answered as one that does not exist, body for body
- `rbac-e2e.sh` — `GET /api/me` for four users; a user sees only their threads, and so does an administrator: nobody lists (`?owner=` is 400) or reads another's thread, 404 for every role, ADR 0039; a wrong audience is 401; `chat-only` is refused the coder and listed only the chat

## People's own MCP servers

- `user-tools-e2e.sh` — the MCP servers people add themselves, ADR 0046: `tool-maker` holds `tools.user.add` and adds a server with no authentication, one with a bearer token and one with an API key, lists, renames, re-keys, moves and deletes them; a stale revision, the ninth server and a URL the guard refuses are refused, another person's server is a 404, a user without the permission is 403; the secrets are sealed in Postgres and in no answer or log; needs no agent
- `user-tools-relay-e2e.sh` — an agent calls a person's own server, ADR 0046 slice 5: `tool-maker` adds "My search" with a token made up for the run (`mock-mcp-search` accepts any token that starts with `MOCK_MCP_TOKEN_PREFIX` and journals the SHA-256 of the one each call carried, its `Host`, and every request that reached it), a chat created with its `u-` id attached has its scripted model, `[mock:own-search]`, call `<u-id>__web_search`, a name it reads from the request with WireMock's templating: one step with `icon: mcp-server:<u-id>` and the server's name as its label, the mock sent exactly that token, and the token is in no answer, export, frame, model request, journal or log; another person naming the id is 422; the same person with the role taken away (`OIDC_ROLES=user` of `dev/auth-header.sh`, the same subject) has the server detached in the commit of their next message, and with it back a `PUT` attaches it and a message calls it; a detach answers without the tool; `mock-mcp-search.strangers.test`, an alias of the mock that only a `*.strangers.test` entry of `userToolServers.egress.allow` admits (and a `*.` entry never lifts the private ban), is accepted and attached and refused at the connection with nothing sent to the mock under that name; a wrong key is a 401, `needs_reauth`, an attach refused with `tool_server_needs_auth`, and a new key makes it work

## The window tools

- `windows-e2e.sh` — the window tools, ADR 0092 slice 3, on the fake adapter of an orchestrator built with the Cargo feature `window-fake`, which `compose.yaml` and `coder-e2e.yml` pass as `ORCH_FEATURES`: `GET /api/config` says `windows: {adapters: ["fake"]}`; the chat's scripted model, the script `[mock:window]` of `mock-persona`, calls `window_open` on a public address, `window_look` and `window_close` on the window the open result named, read from the request; the frame is an `artifact:` reference and never bytes, and the last result is `{"closed":true}`; skipped when the build lacks the feature, a failure in CI.

## The coder

- `agent-folder-e2e.sh` — the coder restarted on an edited copy of its folder
- `coder-e2e.sh` — chat to pull request, the coder's work as a tree of steps with each tool step's input and output, and its answer shown live, GitHub read over MCP, the credential a token or, with `GITHUB_AUTH=app`, a GitHub App
- `workspace-e2e.sh` — the coder needs no repository: a repository it creates, or a second one it adds, only after the person answers a form with yes
- `artifact-e2e.sh` — the coder, listed as `coder-share` with no gate, makes an SVG, a PNG and a JSON file and shares them with `share_file`; the log keeps only references, a surface places two as `Image`s after the files, and the API serves the bytes to the owner, the SVG sanitized, and 404s another user; its script `[mock:share]` is ours in `dev/wiremock/coder-share/`, mounted beside the vendored mappings
- `kagent-e2e.sh` — needs a kind cluster and the override above, `KAGENT_VERSION=0.10` or `1.x`: the orchestrator against a kagent agent over plain A2A 1.0, the agent is listed, a first message that names no contextId is answered and the thread's binding adopts kagent's context (ADR 0055: kagent refuses one it did not assign), a second continues it, the run starts and finishes; a call with no bearer and a made-up contextId are recorded as findings; 1.x adds a paused task shown as `blocked`; CI is `kagent-e2e.yml`, the light 0.10 job on every pull request that touches the A2A client, the dispatcher or the stores, the 1.x job weekly

## Runners and helpers

- `verify-e2e.sh`, `verifier-e2e.sh`, `ci-e2e.sh`, `mcp-e2e.sh`, `split-e2e.sh`, plus `e2e-all.sh` (all but split and
  kagent), `check-mocks.sh` and `check-agent-mocks.sh`, and `export-thread.sh` (saves a thread as one JSON file to
  send a developer, the script form of the web's Export JSON); CI runs them in `coder-e2e.yml`; `dev/README.md`
  documents the scenarios.
