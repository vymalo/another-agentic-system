# AG-UI binding: Verification (the gate) (2 of 12)

[All parts](../verification-the-gate.md)

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: verification (the gate)
  [*] --> Queued
  Queued --> Working: the agent works
  Working --> Verifying: completed (SUBAGENT_FINISHED, no RUN_FINISHED)
  Verifying --> Done: every required source passed (RUN_FINISHED success)
  Verifying --> Queued: a source failed, attempts left (vymalo.rework, SUBAGENT_STARTED)
  Verifying --> Failed: a source failed on the last attempt (RUN_ERROR checks_failed)
  Done --> [*]
  Failed --> [*]
```

- **The run stays open** while the thread is `queued`, `working` or `verifying`, so a client that reads until the
  terminal event sees the whole job. A consumer that treats `SUBAGENT_FINISHED` as the end of the work is wrong under a
  gate; the reference client does not (it ends on `RUN_FINISHED`).
