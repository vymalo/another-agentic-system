# Job lifecycle

Target design. Back to [Runtime view](../06-runtime-view.md).

![States: Queued, Planning, Working, Verifying, Reviewing, AwaitingYou, Done, plus Failed, Blocked and Cancelled.](job-lifecycle.svg)

- The two backward edges (checks fail, change requests) carry concrete findings and are bounded by budgets: attempts, wall clock, tokens.
- Exhausting a budget ends in `Failed` with the findings in the chat, never a silent "done".
- A finished job is not the end of the thread: the next message starts the next job.
- `Blocked` goes back to `Planning` when you answer in chat.
- Cancel is possible from `Queued`, `Planning` and `Working`.

The built subset is in [Verifying and rework](verifying.md).
