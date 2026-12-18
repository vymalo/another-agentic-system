# Golden event transcripts: Connect streams

This page is part of [Golden event transcripts](../README.md).

## AG-UI streams (continued)

### Connect streams

[`agui/connect-<name>.agui.json`](../agui/) is what the **connect stream** (`GET /agui/threads/{threadId}/connect`,
see [`../agui.md`](../../agui/connect-binding/connect-binding.md#connect-binding)) sent a **viewer**, over real HTTP, in the same frame format:
everything, including the user messages the requester holds already. The consumer's thread id is
`<thread-id>`.

| File | Thread | What the viewer reads |
|---|---|---|
| `connect-echo.agui.json` | `echo hi` | the replay of one finished run (`?mode=run`, so the stream ends) |
| `connect-ask.agui.json` | `ask about branches`, answered `main` | the replay of two runs on one stream: interrupt, then success |
| `connect-cancel.agui.json` | `slow work`, cancelled | the replay of a cancelled run |
| `connect-verify-green.agui.json` | `verify-red-once fix the login` under the gate | the replay of one run across two attempts: `verifying`, `vymalo.check` (failed), `vymalo.rework`, the second subagent, `vymalo.check` (passed), success |
| `connect-verify-red.agui.json` | `verify-red fix the login` under the gate | the same over three attempts, ending in `RUN_ERROR` `checks_failed` |
| `connect-verify-verifier-green.agui.json` | `verify-reviewed fix the login` under a gate that requires the verifier | the replay of one run: the verifier as a subagent (findings, then a pass), two attempts, success |
| `connect-verify-verifier-red.agui.json` | the same, against a verifier that never passes | three attempts and three verifier subagents, ending in `RUN_ERROR` `checks_failed` |
| `connect-ci.agui.json` | `verify-ci fix the login` under a CI gate, a red report then a green one | the replay of one run across two attempts with a `vymalo.ci` card for each report |
| `connect-cursor.agui.json` | `gate hold`, the client held log event 2 and reconnects with `Last-Event-ID: 2` | the **preamble** (`RUN_STARTED` of the same run, `SUBAGENT_STARTED`, `STATE_SNAPSHOT`, none with an `id:`), then the rest of the run |
| `connect-title.agui.json` | `echo hi`, finished, then renamed `Fix the build` | the replay of the run, every snapshot of it saying the title the thread has now, then the rename's own run: `RUN_STARTED`, `STATE_SNAPSHOT`, `RUN_FINISHED` with nothing between |
| `connect-description.agui.json` | `echo hi`, finished, then described `Saying hi to the agent.` by a person | the replay of the run, every snapshot of it saying the description the thread has now, then the description's own run: `RUN_STARTED`, `STATE_SNAPSHOT`, `RUN_FINISHED` with nothing between |
| `connect-fork.agui.json` | `echo one`, `echo two`, the second message edited into a fork (`{replace, text}`) | the replay of the fork: the first run of the parent (events 1-5), the marker run, then the edited message's run (job 2, `forkedFrom` in every snapshot) |
| `connect-fork-blocked.agui.json` | `ask about branches`, forked while it waits (`{after}`), then a run **on the fork** with the messages the screen holds (`msg-1`, the copy's) and `echo thanks` | the parent's run ending in its interrupt, the marker run, then the run of the new message: accepted, job 2; the question is not an interrupt of the fork |

[`agui/capabilities-<agent>.json`](../agui/) is the `AgentCapabilities` document
(`GET /agui/agents/{agentId}/capabilities`, see [`../agui.md`](../../agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)) of the two
agents of the end-to-end world: `coder` (its card lists release channels) and `plain` (it does not). Not
`*.agui.json`: it is a document, not a stream, and the reference client has no reader for it; the
Rust tests validate it against the vendored schema (`#/$defs/AgentCapabilities`).

- **Producer:** `orchestrator/crates/e2e/tests/agui_connect.rs` (`connect_streams_match_docs_api_examples`,
  `capabilities_match_docs_api_examples`); `UPDATE_GOLDEN=1 cargo test -p orch-e2e --test agui_connect`
  regenerates them; review the diff.
- **Consumers:** `tools/agui-conformance` reads the `connect-*` streams like the others, as one connect
  stream through `connectAgent` and each run alone through `runAgent`.
