# AG-UI binding: Outbound: log event → AG-UI (continued) (18 of 21)

[All parts](../outbound-log-event-ag-ui-continued-2.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| Any other event | No run open, not user input (a webhook, a timer, a late delivery failure) | A producer-initiated run: `RUN_STARTED{runId:"run-<seq>"}` with no input echo, the event's frames, then closed by the same rules (open question 17) |

- **When a run closes.** The core appends `thread_state` when the thread *enters* `blocked`, `idle`, `done`, `failed` or
  `cancelled`, right after its cause. A run closes at that `thread_state` event: the cause (`agent_status`, `error`) only
  prepares it. A delivery `error` and a refused cancel look alike in the log. The `thread_state` that follows an `error`
  (or its absence) decides for the projection, and a refused cancel leaves the run open.
  An event that arrives when **no run is open** (the thread is blocked or finished) opens a producer-initiated run. The run
  closes in the same step, by the state the thread stands in:
  - blocked on a question: `RUN_FINISHED` interrupt (the pending interrupt is raised again under its own id);
  - blocked or finished by an error: `RUN_ERROR`;
  - `idle` or `done`: success;
  - `cancelled`: cancelled.
