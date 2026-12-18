# AG-UI binding: Verification (the gate) (5 of 12)

[All parts](../verification-the-gate.md)

- **Rendering rules** (what the web does, and what another consumer should): a `vymalo.check` card is replaced in place
  by its message id; a `stale` one is muted and marked as stale, because it decided nothing; the status is words first
  (passed, failed, pending), colour second. `findings`, `summary`, `name` and `commit` are drawn as plain text, never
  as markdown or HTML, and a long finding is cut with a control to read the rest. An unknown field is ignored, and a
  payload without a `source`, an `attempt` and a known `status` (or, for `vymalo.rework`, an `attempt` and
  `maxAttempts`) draws nothing. The counter "attempt/maxAttempts" is shown only while `job` is present.

- **Running out of attempts** is `RUN_ERROR` with `code: "checks_failed"`; the message names the source and the last
  findings. It is not `agent_failed`: the agent did its work, and the work did not pass.
