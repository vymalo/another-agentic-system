# AG-UI binding: Inbound: AG-UI → core input (continued) (7 of 13)

[All parts](../inbound-ag-ui-core-input-continued-2.md)

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: sending while an agent works
  [*] --> RunOpen: RUN_STARTED run-1
  RunOpen --> RunOpen: agent events
  RunOpen --> NextRun: a user_message arrives, run-1 is finished and the invocation suspended
  NextRun --> RunOpen: RUN_STARTED with the runId of the message, the next agent event re-opens the invocation
  RunOpen --> [*]: thread_state done or failed or cancelled or blocked
  note right of NextRun
    The thread's state does not move:
    still working (or queued, for a message
    that abandons a verification)
  end note
```

What each side reads:

- **The response to the POST that carried the message** is the run the message opened: it starts at `RUN_STARTED` under the
  request's `runId` (it never contains the run that ended, which would end it at once), does not repeat the message the
  consumer holds, and ends with the job that run was opened in. **The response of the run that was open** ends at the message:
  `SUBAGENT_FINISHED` (suspended, no ids) → `STATE_SNAPSHOT` → `RUN_FINISHED{outcome:{type:"success"}}`. `success` says the
  *run* is over, not the thread: the snapshot before it says `working` (or `queued`). A client that reads `thread.state`, as the
  web does, is not misled.
