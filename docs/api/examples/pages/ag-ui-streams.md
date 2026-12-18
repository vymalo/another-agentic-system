# Golden event transcripts: AG-UI streams

This page is part of [Golden event transcripts](../README.md).

## AG-UI streams

[`agui/<name>.agui.json`](../agui/) is what a **viewer** (an AG-UI connect stream, see
[`../agui.md`](../../agui.md)) is shown for the same log: the frames `orch-agui-projection` produces
from each `<name>.events.json`, as an array of `{"id"?: <seq>, "event": <AG-UI event>}`. `id` is the
SSE `id:` a client resumes from, and is present only on the last frame of a log event with no text
message open. `threadId` is `<thread-id>` (a real thread id in any stream); the runs are
`run-<seq>`, the invocations `sub-<seq>`, and the interrupt `int-<seq>`.

- **Producer:** `orchestrator/crates/agui-projection/tests/golden.rs` projects the `*.events.json`
  files above (with placeholders made real, and `stream.feed.json` and `reasoning-live.feed.json` through the live overlay) and fails when a file differs.
  `UPDATE_GOLDEN=1 cargo test -p orch-agui-projection --test golden` regenerates them; review the
  diff.
- **Consumers:** the same test checks every event against the vendored AG-UI schema and every
  stream against the well-formedness rules; `tools/agui-conformance` feeds the frames, as SSE, through
  the reference client (`@ag-ui/client` 1.0.0) in CI; `web/mock/golden.test.ts` requires the mock
  server to produce them, and `web/src/features/chat/lib/agui/runtime-goldens.dom.test.tsx` runs them
  (and the `connect-*` ones) through the runtime the chat surface uses, `@assistant-ui/react-ag-ui`
  with `web/patches` applied, and checks the transcript.

The `verify-green.agui.json` and `verify-red.agui.json` goldens are the verification gate a viewer reads (ADR 0018,
[`../agui.md`](../../agui/verification-the-gate/verification-the-gate.md#verification-the-gate)): **one run** for all the attempts, `SUBAGENT_FINISHED` at each
`completed` and never `RUN_FINISHED` until the job is done or out of attempts, the `job` of every `STATE_SNAPSHOT`
(`attempt`, `maxAttempts`, `gate`, `sha`), the `vymalo.check` card of each source in each verification of each attempt (`check-<attempt>-<verification>-<source>`),
`vymalo.rework` (`rework-<attempt>`) and the subagent of the next attempt (`sub-<seq of the rework>`). Their event logs are
produced with the fake agent's `verify-*` scripts, whose commits are `<attempt as 40 hex digits>`. The reference client's
`expected/verify-green.json` shows the last state it holds: `done`, attempt 2, and one card per source and attempt.

The `verify-verifier-green.agui.json` and `verify-verifier-red.agui.json` goldens are the same story with a **verifier agent**
([`../agui.md`](../../agui/the-agent-s-checks-artifact/the-agents-checks-artifact-3.md#the-verifier-as-a-subagent)): the verifier is a subagent of its own (`sub-verify-<verification>`,
named after the agent), started by the `pending` card of the `verifier` source and ended by its verdict
(`SUBAGENT_FINISHED` with `result: {"passed": …}`), so the green one has four subagents (the worker, the verifier, the worker,
the verifier). Their event logs are produced with the fake agent's `verify-reviewed` script (a worker that pushes and says what it
did) and the fake verifier's scripts `FindingsThenPass` and `AlwaysFail`.

The `catalog.agui.json`, `run-catalog.agui.json` and `connect-catalog.agui.json` goldens are the UI catalog a viewer and a requester read
([`../agui.md`](../../agui/locale/commands-3.md#the-ui-catalog), ADR 0023): the `ui_catalog` event has **no frame**, so each run is an ordinary run, and the only trace
is `thread.uiCatalog` (`{catalogId, version, digest}`) in every `STATE_SNAPSHOT`: version 1 in the first job, version 2 from the second job on, and
still version 2 in the third, whose version-1 catalog was known already. The reference client's `expected/catalog.json` shows the last state it holds.

The `file.agui.json` golden is a file the artifact store keeps ([`../agui.md`](../../agui/reasoning/reasoning-6.md#typed-artifacts), ADR 0032): the artifact is one
`vymalo.artifact` activity (`evt-3`, in the agent's invocation) of `kind: "file"` with `href` (`/api/threads/<thread-id>/artifacts/<sha256>`),
`sha256`, `size`, `filename` and `preview: "image"`, and nothing of the file's bytes; the file is fetched from `href`. The reference client's
`expected/file.json` shows the activity among the messages.

The `fork.agui.json` and `fork-blocked.agui.json` goldens are the forks a viewer reads ([`../agui.md`](../../agui/forks/forks.md#forks), ADR 0029): the
parent's frames up to the cut, with the parent's ids and resume points (`run-1`, `evt-1` … `id: 5`), then **the marker as a run of
its own** (`run-<seq of thread_forked>`: `ACTIVITY_SNAPSHOT` `vymalo.fork` with the id `fork-<seq>`, a `STATE_SNAPSHOT` that says `done` and
`thread.forkedFrom`, `RUN_FINISHED` success), then the fork's own life: its first snapshot says `jobNumber: 2` and `forkedFrom`, and every
snapshot after the marker does. The copy's snapshots, before the marker, do not. The reference client's `expected/fork.json` shows the
last state it holds: three runs (the parent's, the marker's, the fork's), the marker among the messages as an activity.

The `steer.agui.json` and `stop-and-send.agui.json` goldens are a message sent while the agent works a viewer reads
([`../agui.md`](../../agui/inbound-ag-ui-core-input-continued-2/sending-while-an-agent-works.md#sending-while-an-agent-works), ADR 0036): the message **ends the open run and opens its own** (`run-1`,
then the message's `run-2`), the agent's invocation is suspended with the first (`SUBAGENT_FINISHED` `suspended`, no interrupt ids) and
re-opens under the same id in the second, and the user message carries `vymalo.delivery` (`steer`, `interrupt`) in its metadata. In
`steer` the agent lists `steer/v1`, so its task reads the message in the same job (its invocation `sub-2` is the one that re-opens and says what it read) and the second run ends with that job; in `stop-and-send` the cancelled task says `canceled` in the run of the message, the `vymalo.job` activity and a
`STATE_SNAPSHOT` with `jobNumber: 2` mark the boundary, and the next job ends the run (`done` is shown once, for the job that was judged).
`run-steer.agui.json` and `run-stop-and-send.agui.json` are the two **responses** the consumer reads, in order: the first run's, which ends
at the message, and the message's.

The `ask-agent.agui.json` golden is asked agents a viewer reads ([`../agui.md`](../../agui/asked-agents-as-subagents/asked-agents-as-subagents.md#asked-agents-as-subagents), ADR 0026): each ask is a
**subagent** named after the asked agent (`sub-ask-<n>`) nested by `parentSubagentRunId` under the subagent that asked, and a `vymalo.ask`
activity (`ask-<n>`, said again with `replace` when it ends). `sub-ask-1` and `sub-ask-3` are started in the agent's invocation (`sub-2`);
`sub-ask-2`, the ask `coder` made, is started in `sub-ask-1`, and **ends first**. A completed ask ends its subagent with `SUBAGENT_FINISHED`
and `result: {state: "completed"}`; the failed one (`sub-ask-3`) with `SUBAGENT_ERROR` `ask_failed`. The reference client's
`expected/ask-agent.json` shows the four subagents with the one each runs in (`parent`) and the three activities with what they ended with.

The `steps.agui.json` and `steps-ask.agui.json` goldens are the nested steps a viewer reads
([`../agui.md`](../../agui/the-agent-s-checks-artifact/the-verifier-as-a-subagent-5.md#nested-steps), ADR 0025): a sub-agent step is a **subagent** of the run
(`sub-step-<seq>`, started in the agent's invocation) and every step is a `vymalo.step` activity
(`step-<seq>`, said again with `replace: true` at each event of the step), a command is attributed to the sub-agent that
runs it, and a failed command is an activity and no more (the run goes on). In `steps-ask` the step is open when the agent asks:
its subagent suspends with the invocation (`suspended`, no interrupt ids of its own), and in the run that resumes the end of
the command and of the sub-agent only say their activities again, attributed to the invocation. The reference client's
`expected/steps.json` shows the tree it holds: both steps `completed` (or `failed`), with their paths and their `startedAt`.

The `working.agui.json` golden is working text and the turn's answer a viewer reads ([`../agui.md`](../../agui/the-agent-s-words/outbound-log-event--ag-ui-continued.md#the-agents-words), ADR 0031):
the two assistant messages of the turn say what they are for on their `START`, `msg-3` `metadata["vymalo.purpose"]: "working"` (the sentence before
the command) and `msg-5` `"answer"` (the reply that ends the turn), the status that repeats the answer says no more, and a
message that is not marked has no member. The reference client reads both as plain assistant messages (`expected/working.json`).

The `stream.agui.json` golden is the live text a viewer reads ([`../agui.md`](../../agui/the-agent-s-words/the-agents-words-6.md#live-text), ADR 0027): the reply `msg-3` is
opened by its first piece (`TEXT_MESSAGE_START` with `metadata["vymalo.live"]`), grows by two more (`CONTENT` with the `offset`, in UTF-16
code units, of what was said before), and is completed by the log's message: `CONTENT ""` with `{offset: 18, final: true}` and `END`
with `{final: true}` and the `id: 3`, while the status that repeats the words says no more. None of the live frames has an `id:`.
The reference client's `expected/stream.json` shows one message, `msg-3`, with the whole text.

The `reasoning.agui.json` golden is what a viewer reads of a model's reasoning that only the log says ([`../agui.md`](../../agui/reasoning/outbound-log-event--ag-ui-continued.md#reasoning), ADR 0044): inside
the open invocation and before the reply, the five events of one span, `REASONING_START` (the actor's metadata), `REASONING_MESSAGE_START{role: "reasoning"}`,
`REASONING_MESSAGE_CONTENT`, `REASONING_MESSAGE_END` and `REASONING_END`, the last with the event's `id:`. `reasoning-live.agui.json` is the same reasoning
heard live: `REASONING_START` and `REASONING_MESSAGE_START` with `metadata["vymalo.live"]`, `REASONING_MESSAGE_CONTENT` with the `offset` of what was said
before, and then the log's reasoning **continues** it (no second `START`, `CONTENT` with the rest and `{offset, final: true}`, both ends `{final: true}`), before the reply's live frames. The reference
client reads both as one message of `role: "reasoning"` and one assistant message (`expected/reasoning.json`, `expected/reasoning-live.json`).

The `usage.agui.json` golden is what a viewer reads of token usage ([`../agui.md`](../../agui/a-person-starts-sends-and-closes-a-session/token-usage.md#token-usage), ADR 0056): a `CUSTOM` `vymalo.usage` per
call (the event's data, `by` and `at`), the agent's own under its invocation `sub-2` and `c2` under the sub-agent step's `sub-step-4`
(`by: {kind: "subagent", name: "Researcher"}`), a `CUSTOM` `vymalo.usage_total` with the task's totals, and `RUN_FINISHED.usage`: the
task's totals, one entry per provider and model. The reference client hands the `CUSTOM` events on and keeps the run's usage
(`expected/usage.json`, its `custom` and `runs[0].usage`).

The `ci.agui.json` golden is the CI gate a viewer reads (ADR 0017, [`../agui.md`](../../agui/verification-the-gate/ci-results-vymaloci.md#ci-results-vymaloci)): **one
run** across two attempts, the `vymalo.check` card of the source `ci` (`check-1-1-ci`, pending, then failed), between them
the `vymalo.ci` card of the report (`ci-<sha>-ci/build`, `replace: true`: conclusion, `passed`, `shortSha`, url and
summary), `vymalo.rework`, the next attempt's subagent, and the same again for a green report on the second commit.
Its event log is produced with the fake agent's `verify-ci` script and two reports the test sends through the inbox.

The `a2ui.agui.json` golden is the A2UI story a viewer reads: the surface as **two snapshots of one
activity** (`a2ui-3`, `replace: true`, the second carrying both payloads), the question, then the run of the
user's action (`vymalo.action`, no text message) and the answer. It goes through the reference client
like the others; the client's `expected/a2ui.json` shows the surface holding the operations of both.

### Run responses

[`agui/run-<name>.agui.json`](../agui/) is what the **run route** (`POST /agui/agents/{agentId}`, see
[`../agui.md`](../../agui/run-binding/run-binding.md#run-binding)) answered for each scripted behaviour, over real HTTP, in the same
frame format: the **requester's** projection, so the user messages the request itself carried are not
sent back. A scenario with two POSTs (`run-ask`: the question, then the answer as a `resume`) is the
responses in order, one run each. The consumer's thread id is `<thread-id>`; its message and run ids
(`msg-1`, `run-1`, `run-2`) are as it sent them.

| File | POSTs | Ends in |
|---|---|---|
| `run-echo.agui.json` | `echo hi` | success |
| `run-ask.agui.json` | `ask about branches`, then a `resume` answering `main` | interrupt, then success |
| `run-fail.agui.json` | `fail please` | `RUN_ERROR` `agent_failed` |
| `run-cancel.agui.json` | `slow work`, cancelled through `POST /api/threads/{id}/cancel` | cancelled |
| `run-release.agui.json` | `echo ship it` on `coder`, release `staging` in `forwardedProps` | success |
| `run-verify-green.agui.json` | `verify-red-once fix the login` with `forwardedProps["vymalo.gate"] = {"require": ["agent-checks"]}`: **one** response for two attempts | success, `job.attempt` 2 |
| `run-verify-red.agui.json` | `verify-red fix the login`, the same gate | `RUN_ERROR` `checks_failed` |
| `run-verify-verifier-green.agui.json` | `verify-reviewed fix the login`, `plain` requires the verifier in its own entry, so the run asks for nothing: **one** response for two attempts and two verifications | success, `job.attempt` 2 |
| `run-verify-verifier-red.agui.json` | the same, against a verifier that never passes | `RUN_ERROR` `checks_failed` |
| `run-ci.agui.json` | `verify-ci fix the login` with `forwardedProps["vymalo.gate"] = {"require": ["ci"]}`; the test reports CI through the inbox while the run is open: **one** response for two attempts | success, `job.attempt` 2 |
| `run-fork.agui.json` | `echo one` on a thread, a fork of it (`POST /api/threads/{id}/fork {after}`), then one POST on the **fork** with the messages the screen holds (`msg-1`, the copy's) and a new one (`msg-2`, `echo two`): accepted, one response, job 2, every snapshot with `forkedFrom` | success |
| `run-steer.agui.json` | `steerable refactor the parser`, then, while the agent works, a second POST with `msg-2` and `forwardedProps["vymalo.send"] = "steer"` (ADR 0036): **two** responses, the first run's (it ends at the message with `SUBAGENT_FINISHED` suspended and `RUN_FINISHED` success) and the message's (`run-2`, which ends with the job, which is one job: the task read the message) | success, success |
| `run-stop-and-send.agui.json` | `slow refactor the parser`, then `msg-2` with `vymalo.send = "interrupt"`: the first run's response ends at the message; the second shows the cancelled task, the job boundary and the whole of job 2 | success, success |

- **Producer:** `orchestrator/crates/e2e/tests/agui_run.rs` (`run_responses_match_docs_api_examples`);
  `UPDATE_GOLDEN=1 cargo test -p orch-e2e --test agui_run` regenerates them; review the diff.
- **Consumers:** `tools/agui-conformance` reads them like the others.
