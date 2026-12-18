# A2A extension: thread tools (v1): As built, part 2

Part 2 of [A2A extension: thread tools (v1): As built](as-built.md).

- **The step's id** is `tool-<callId>` when the request's `callId` is usable (a string of 1 to 256 bytes with no control
  character, and short enough for a step id), so a retried call is the same step again (the ledger coalesces it; the call is
  made again upstream, as said above); otherwise `tool-<uuid>`. `parentStepId` is the agent's own id, which the adapter
  prefixed with the task id when it logged the agent's steps, so the relay's step nests under `<task id>/<parentStepId>`
  (the thread's binding names the task); without a task or a parent the step is at the top, which is where the agent's own
  top steps are (the log has no step for the agent's invocation).
- **The step is attributed** to the calling agent with the revision that serves its task, and is one `start` and one `end`
  (a step that cannot be recorded is logged, never fails the call). In `blocked` and `verifying` the core drops a step, so a
  call made then has none; in a finished thread the call is not made at all (the "task is over" row).

Next: [part 3](as-built-3.md).
