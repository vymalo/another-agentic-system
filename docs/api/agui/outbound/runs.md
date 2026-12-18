# Runs, closing and late events

- **Opening a run** is `RUN_STARTED{threadId, runId, protocolVersion:"1.0"}` then `STATE_SNAPSHOT{snapshot:{thread}}`. The **requester** (the POST) skips the text triad of a user message whose id came in its own `RunAgentInput`. A **viewer** (a connect stream) gets everything.
- **When a run closes.** The core appends `thread_state` when the thread *enters* `blocked`, `idle`, `done`, `failed` or `cancelled`, right after its cause. A run closes at that `thread_state`; the cause (`agent_status`, `error`) only prepares it. A delivery `error` and a refused cancel look alike in the log. The `thread_state` that follows (or its absence) decides. A refused cancel leaves the run open. The invariant between transactions: a run is open exactly when the thread is `queued`, `working` or `verifying`.
- **Late events.** An event with **no run open** (blocked or finished thread; also a webhook, a timer, a late delivery failure) opens a **producer-initiated run**. It is `RUN_STARTED{runId:"run-<seq>"}` with no input echo, the event's frames, then a close in the same step by the thread's state. A client with nothing else to show for it drops it (the web does). On an **active** thread the run opens as for any event.

| Thread state | Close |
|---|---|
| blocked on a question | `RUN_FINISHED` interrupt (the interrupt again, same id) |
| blocked or finished by an error | `RUN_ERROR` |
| `idle` or `done` | success |
| `cancelled` | cancelled |

A wait repeated while blocked (`input_required` with a new detail) is such a run and mints a new interrupt.

