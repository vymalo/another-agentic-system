# Scenarios — what each `dev/*-e2e.sh` asserts

For agents. The page for people is [`dev/README.md`](../../dev/README.md) ("Run the scenarios"), and the index
that points here is [`CLAUDE.md`](../../CLAUDE.md). This page is not published: the site builds from `docs/` only.

One script per scenario, each asserting the chain end to end against the local stack — the compose services,
the mock agents, the mocks and the edge. What each asserts, script by script, in the words the agent index used to
carry, is below; the commands, the ports and the services are in `dev/README.md`.

```sh
cargo xtask dev e2e-all              # every scenario, one after the other, then a summary
cargo xtask dev e2e-all verify mcp   # only these
```

CI runs them in `coder-e2e.yml` (`kagent-e2e.yml` for the two kagent jobs).

When a `coder-e2e.yml` step fails, its "Logs and journals" step prints three things. First, each container's health record:
the last five probe outputs and the failing streak. Then the logs that `cargo xtask ci compose-diag` saved before each later
step recreated containers. Last, the current logs. Read the saved logs first when a container is "unhealthy": the container
that failed may already be gone. The helper never fails a job.

A scenario that needs docker
reads the artifact volume or the orchestrator's log with `docker compose`; one that needs a kind cluster says so.
A scenario that is `unrun until CI has run it` was written where no docker was available: its green is CI's claim,
not a local one.

## Chat and agents

- `cargo xtask dev e2e greeting` — "hi" gets the coder's greeting
- `cargo xtask dev e2e agents` — three agents, each answers in its role, the researcher's search a step with its input and output. A person starts, steers and stops a session of the chat's planner, up to adam's limit of working rounds
- `cargo xtask dev e2e questions` — the coder asks three questions as one set (`questions/v1`). The interrupt carries it. A broken answer is 422 with its code, and a good one reaches the coder as data
- `cargo xtask dev e2e cards` — the researcher answers with one surface of cards and a graph
- `cargo xtask dev e2e tools` — a web search attached to a chat. `GET /api/tool-servers` lists it with its icon. The chat's model calls the relayed tool, and the call is one step with `icon: mcp-server:websearch`, its input and output. The search is sent the configured bearer and header, and no secret is in the export or frames. After a detach the chat answers "No web search attached"
- `cargo xtask dev e2e steer` — a message sent while an agent works, the chat on a model that takes 20 s. Send is read by the running task, whose next model request ends with it, in one job. Stop & send ends the task `canceled` within 5 s and job 2 continues it. The script `[mock:slow]` is ours
- `cargo xtask dev e2e mentions` — the owner's football sentence mentioning `@researcher @browser @coder`.
  - A mention of an unknown agent is 422 and writes nothing.
  - The chat's model is the script `[mock:football]` of `mock-persona`. It calls `ask_agent` on `mock-researcher`, `mock-browser` and `mock-coder`, WireMock agents, in order.
  - The log has three `ask_started` by `main`, each `ask_finished` completed. Each agent is sent only its own request.
  - The final message names the three answers. The AG-UI stream has `SUBAGENT_STARTED` `sub-ask-1..3` under the chat's run.
  - The asked agents are mocks, so no child step under an `ask-<n>` is asserted. The scenario's header says why.
- `cargo xtask dev e2e browser` — the browser agent, ADR 0057, on a scripted `mock-browse`.
  - `browser` is a folder served by `adam-agent`. Its sidecar is obscura, a headless browser with an MCP server, in one network namespace.
  - `browser-obscura` holds that namespace, with `--allow-private-network` in dev only.
  - A person mentions `@browser` to the chat, whose `[mock:browse]` script asks it with `ask_agent`.
  - The browser resets, opens `browser-site` (`dev/browser-site/`, Caddy), reads it and takes a screenshot. The answers hold words only that page has.
  - Obscura refuses a request without its bearer. The folder is the chart's `deploy/chart/files/browser/`.
- `cargo xtask dev e2e chat-browser` — needs `dev/compose.chat-browser.yaml`. This override gives the chat agent the browser as a remote sub-agent with `files: true`.
  - The chat's scripted model asks the browser, and the browser's calls obscura's screenshot tool.
  - The screenshot is an `artifact` of the chat thread's run.

## Usage and the usage ledger

- `cargo xtask dev e2e usage` — token usage, ADR 0056: `mock-usage`, a WireMock agent of ours, `dev/wiremock/usage/`, that lists `usage/v1`. It reports three model calls, one under a sub-agent step and one said twice. It keeps its totals on the task. The log gets three `model_usage` attributed to the agent or the step. A `model_usage_total` is read with `GetTask` and carries the task's `sandbox`. That is the time a run's commands used in a pod (adam-rs ADR 0043, ADR 0056 amended 2026-10-27). AG-UI says `vymalo.usage`, `vymalo.usage_total` (with the sandbox) and `RUN_FINISHED.usage` (the tokens alone). `mock-coder`, whose card does not list it, is asked for none and its thread has none
- `cargo xtask dev e2e usage-ledger` — the usage ledger of the people, ADR 0065: two threads of `mock-usage` by `usage-ledger@example.com`, a user of `mock-oidc/users.json` that no other scenario uses. `GET /api/me/usage` answers `tasks: 2`, and per model the sum of the two tasks' totals priced by the `usage` table of `dev/orchestrator.yaml`. `glm-5.3` is priced; `glm-5.3-mini` is left unpriced (`price: null`, `complete: false`, named). The sandbox is priced, and the total is the sum of the priced lines. The expected amounts are constants computed by hand in the scenario. Another user reads an empty complete month, and `?owner=` is 400. A bad month is 400 and no token 401. One thread is deleted and the answer is the same, with nothing of the threads in it. Skipped on a second run on the same database

## The access tier

- `cargo xtask dev e2e tier` — the access tier, ADR 0061: `mock-tiered`, a WireMock agent of ours, `dev/wiremock/tiered/`, whose card lists `access-tier/v1` with the four tiers and the default `auto`; the capabilities document says them, a message that names a tier is logged with it, sent with the extension activated and the tier in its metadata, its echo is logged on `agent_status`, each message names its own tier and one that names none activates nothing; a word that is not a tier is 400 and a tier for `mock-coder`, whose card does not list it, is 422 with nothing written
- `cargo xtask dev e2e tier-real` — the access tier on the real coder, `coder-share`: its capabilities list `plan`, `edits` and `auto` up to its `MAX_ACCESS_TIER` (unset: `auto`); the scripted model `[mock:tier]`, `dev/wiremock/coder-tier/` ours, makes the same `start_scratch` and `write_file` whatever the tier, and a message at `plan` has them withheld and refused by the coder, its result *needs the edits access tier* in the model's next request, while at `edits` nothing is refused; the echo is logged on `agent_status`; `bypass`, above the cap, is a 422 with no thread; unrun until CI has run it

## Child sessions

- `cargo xtask dev e2e child-sessions` — child sessions, ADR 0072. `mock-sessions` is a WireMock agent of ours, `dev/wiremock/sessions/`. Its card lists `child-sessions/v1`, and it serves it as adam does.
  - The first `Task` says its sessions. The event `opened` comes while the parent works, and the parent ends while the helper still works.
  - The round, held 2.5 s, is served by `SubscribeToTask` and `GetTask` to a request that activates the extension. Another request is refused with `InvalidParams`. The round reports and closes the session by its own object.
  - The helper is exactly one child thread (`childOf`, `nestedUnder`, in the person's list). Its log is the round alone, read by task.
  - The agent got exactly `SendStreamingMessage` once, `GetTask` and `SubscribeToTask`: nothing was sent for the child.
  - The parent's log has `child_session_opened`, `child_session_reported` and `child_session_closed` once each.
  - The helper's usage is `counted: false`. `GET /api/me/usage` counts the parent's totals once, exact per model.
  - That count is the difference of the month of `child-sessions@example.com`, a user no other scenario uses. So it runs again on the same database.
  - The AG-UI stream has the `planner` subagent with `vymalo.childThread` and the `vymalo.session` card. The child's stream has the `vymalo.job` card with the round.

## Team chat

- `cargo xtask dev e2e team` — a team chat, ADR 0074. `mock-team` is a WireMock agent of ours (`dev/wiremock/team/`). It has three agent ids: `mock-team-planner`, `mock-team-writer` and `mock-team-reviewer`.
  It answers as the member the orchestrator names ("You are @planner,"). Its answers end with `@writer ...`, `@reviewer ...` and `[checkpoint: ...]`.
  As `team@example.com` the scenario saves a preset and starts a chat that is the lead's. It answers two hand-offs (`decideHandoff`) and one checkpoint (`decideCheckpoint`).
  It checks the log (`team_formed`, `turn_started`, `handoff_proposed`, `handoff_decided`, `team_checkpoint`) and the mock's journal (one message per member).
  It checks the AG-UI cards and `vymalo.member`. Not covered: `read_thread` and the summary (see `cargo xtask dev e2e team-lead`). How-to: `docs/guides/run-a-team-chat-locally.md`.
- `cargo xtask dev e2e team-lead` — the lead of a team reads its thread, ADR 0074. `team-lead` is a folder agent on a scripted model (`mock-team-lead`, `dev/wiremock/model/mappings/team-lead.json`, plain and SSE twin). As `team@example.com` the scenario saves the preset `lead-reads` (lead `team-lead`, member `mock-team-writer` with no turn) and starts a chat with it.
  `[mock:team-read]` makes the lead call `read_thread` (`include: steps`) 30 times: 60 `agent_step` events, the thread ends `done`, the model's journal shows a page of `pieces`.
  `[mock:team-summary]` makes it ask for the summary. The log has 50 events or more. So one `team_summary` event is written, from 1 to a multiple of 50, with the text of `mock-description`. The tool result and the lead's words say the same text.

## Commands

- `cargo xtask dev e2e commands` — commands/v1 on the real coder, ADR 0079: the capabilities document of `adam` lists the folder's `explain`, `fix-checks` and `review`, `chat` lists none, a message `/explain acme/app [mock:commands] <nonce>` (the stub `dev/wiremock/coder-commands`, ours, one plain answer) is logged as typed and reaches the coder's model expanded, the oldest journal request of `mock-openai` with the nonce, and `//explain` as the literal text; the A2A text the orchestrator sends is not asserted; unrun until CI has run it

The threads, platform access, people's own MCP servers, the window tools, the coder and the runners are on
[the second page of scenarios](scenarios-threads-and-tools.md).
