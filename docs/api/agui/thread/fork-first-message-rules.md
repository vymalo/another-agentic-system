# Fork first message: permissions and refusals

- **Who may.** `thread.write` on `from`, which must be the caller's own thread (else 404), and `agent.invoke` for the run's `agentId`. `vymalo.mentions` are checked against that agent as for any first message. `vymalo.uiCatalog` is checked as for a first message and sent to the agent in full (a fork's catalog ledger starts empty).
- **The cut.** `after` is any event of the turn to copy, as for `forkThread`. An event outside the log is **422**; a turn still going on is **409** `code: turn_open`.
- **Where the response starts.** At the `RUN_STARTED` of this run, never in the copied turns (they are folded, not written), as for an ordinary new thread. A client shown the parent opens the fork with `connectThread` for the copy's frames.

- **Not allowed with** `vymalo.gate` or `vymalo.tools` (400): a fork has the deployment's gate and its parent's tools (ADR 0029). A `from` that is a child session's thread is 422 `child_thread`.
