# Settling a team thread

The floor goes back to the person when the team is idle: no turn runs, no fan-out waits, nothing waits for an answer. The job then ends, by cause:

- **`idle`** after a `stop`, an `expired` hand-off, a hand-off over the cap or a checkpoint's `continue`. The work is not finished: the status carries a plain note. If the job pushed work and the gate is active, the gate runs as for an agent's completion instead. The thread goes `verifying`, then `done`, `queued`, `failed` or `blocked`.
- **`done`** when the last turn ended and nothing is routed, proposed or paused.
- **`failed`** when the last turn failed and nothing else runs.

`idle` is not a finished state, though `isTerminal` is true for it. A client MUST NOT show it as finished: the web says "Idle". A message from the person starts the next job, as the lead's turn.

Each of the four `idle` causes sends one push, kind `needs_you` ([notifications](../notifications-v1.md#kinds)), unless the person is present on the thread. 

If the settling write (its own commit) fails, the thread stays as it was and the person's next message starts the next job.

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: a team thread settling
  [*] --> Working: the lead's turn starts
  Working --> Blocked: a hand-off or checkpoint waits
  Blocked --> Working: approve, edit, redirect, auto, after
  Blocked --> Idle: stop, expired, cap, continue
  Blocked --> Verifying: the same, with pushed work under a gate
  Working --> Done: last turn ended, nothing waits
  Idle --> Working: a message of the person
```
