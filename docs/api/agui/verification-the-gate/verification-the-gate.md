# AG-UI binding: Verification (the gate) (1 of 12)

[All parts](../verification-the-gate.md)

## Verification (the gate)

*Built 2026-09-30 (MVP slice 3, [ADR 0018](../../../architecture/09-architecture-decisions.md)).* A thread whose gate
requires a source is not `done` when the agent says `completed`: the orchestrator checks the work, sends the agent back
with the findings while attempts are left, and only then finishes. A viewer sees one run across all the attempts.

```mermaid
sequenceDiagram
  accTitle: Interaction: verification (the gate)
  participant W as Agent (A2A)
  participant O as Orchestrator
  participant U as AG-UI consumer
  W-->>O: artifacts branch and checks (failed), completed
  O-->>U: SUBAGENT_FINISHED, STATE_SNAPSHOT verifying (job attempt 1)
  O-->>U: ACTIVITY_SNAPSHOT vymalo.check check-1-1-agent_checks (failed, findings)
  O-->>U: ACTIVITY_SNAPSHOT vymalo.rework rework-2
  O->>W: a new task in the same context, with the person's request and the findings quoted as untrusted data
  O-->>U: SUBAGENT_STARTED (attempt 2), STATE_SNAPSHOT queued (job attempt 2)
  W-->>O: artifacts branch and checks (passed), completed
  O-->>U: SUBAGENT_FINISHED, STATE_SNAPSHOT verifying
  O-->>U: ACTIVITY_SNAPSHOT vymalo.check check-2-2-agent_checks (passed)
  O-->>U: STATE_SNAPSHOT done, RUN_FINISHED success
```
