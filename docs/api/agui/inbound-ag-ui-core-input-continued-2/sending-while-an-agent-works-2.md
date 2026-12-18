# AG-UI binding: Inbound: AG-UI → core input (continued) (6 of 13)

[All parts](../inbound-ag-ui-core-input-continued-2.md)

```mermaid
sequenceDiagram
  accTitle: Interaction: sending while an agent works
  autonumber
  participant P as Person (web)
  participant S as Run route
  participant L as Event log
  participant V as Projection
  Note over P,V: run-1 is open: the agent works
  P->>S: POST run-2, one new message, vymalo.send = steer | interrupt
  S->>L: user_message with runId run-2 and its delivery, and for interrupt a cancel request
  L-->>V: the event
  V-->>P: response of run-1 ends: SUBAGENT_FINISHED suspended, STATE_SNAPSHOT, RUN_FINISHED success
  V-->>P: response of run-2 starts: RUN_STARTED run-2, STATE_SNAPSHOT, no echo of the message
  Note over P,V: the agent goes on and its next event re-opens the same invocation in run-2
```
