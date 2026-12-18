# Golden event transcripts: AG-UI streams, part 18

Part 18 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

| File | POSTs | Ends in |
|---|---|---|
| `run-stop-and-send.agui.json` | `slow refactor the parser`, then `msg-2` with `vymalo.send = "interrupt"`: the first run's response ends at the message; the second shows the cancelled task, the job boundary and the whole of job 2 | success, success |

- **Producer:** `orchestrator/crates/e2e/tests/agui_run.rs` (`run_responses_match_docs_api_examples`);
  `UPDATE_GOLDEN=1 cargo test -p orch-e2e --test agui_run` regenerates them; review the diff.
- **Consumers:** `tools/agui-conformance` reads them like the others.
