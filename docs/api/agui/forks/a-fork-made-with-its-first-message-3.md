# AG-UI binding: Forks (7 of 13)

[All parts](../forks.md)

- **Who may.** `thread.write` on `from`, which must be the caller's own thread (else 404, as everywhere), and `agent.invoke` for
  the run's `agentId`. `vymalo.mentions` are checked against that agent as for any first message; `vymalo.uiCatalog` is checked as
  for a first message, and sent to the agent in full (a fork's catalog ledger starts empty).

- **The cut.** `after` is any event of the turn to copy, as for `forkThread`: an event outside the log is **422**; a turn that
  is still going on is **409** with `code: turn_open`.

- **Where the response starts.** At the `RUN_STARTED` of this run, never in the copied turns: they are folded and not written,
  so the response is the same as a run that creates an ordinary thread. A client that was shown the parent opens the fork with
  `connectThread` when it wants the copy's frames.
