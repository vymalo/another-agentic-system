# AG-UI streams: run responses

Part of [AG-UI streams](ag-ui-streams.md).

[`agui/run-<name>.agui.json`](../agui/) is what the run route (`POST /agui/agents/{agentId}`, [`agui.md`](../../agui/run-binding/run-binding.md#run-binding)) answered over real HTTP, in the same frame format. It is the requester's projection, so the user messages the request carried are not sent back.

- A scenario with two POSTs (`run-ask`) is the responses in order, one run each.
- The consumer's thread id is `<thread-id>`. Its message and run ids (`msg-1`, `run-1`, `run-2`) are as it sent them.

| File | POSTs | Ends in |
|---|---|---|
| `run-echo` | `echo hi` | success |
| `run-ask` | `ask about branches`, then a `resume` answering `main` | interrupt, then success |
| `run-fail` | `fail please` | `RUN_ERROR` `agent_failed` |
| `run-cancel` | `slow work`, cancelled by `POST /api/threads/{id}/cancel` | cancelled |
| `run-release` | `echo ship it` on `coder`, release `staging` in `forwardedProps` | success |
| `run-ci` | `verify-ci fix the login` with gate `{"require": ["ci"]}`; the test reports CI through the inbox while the run is open: one response for two attempts | success, `job.attempt` 2 |

Producer: `orchestrator/crates/e2e/tests/agui_run.rs` (`run_responses_match_docs_api_examples`); `UPDATE_GOLDEN=1 cargo test -p orch-e2e --test agui_run` regenerates them. Consumer: `tools/agui-conformance`, like the others.

More: [gates, forks and sends](agui-runs-gates.md).
