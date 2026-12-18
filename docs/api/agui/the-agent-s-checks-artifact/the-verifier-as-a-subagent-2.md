# AG-UI binding: The agent's checks artifact (4 of 14)

[All parts](../the-agent-s-checks-artifact.md)

```mermaid
sequenceDiagram
  accTitle: Interaction: the verifier as a subagent
  participant O as Orchestrator
  participant V as Verifier agent (A2A)
  participant U as AG-UI consumer
  O-->>U: SUBAGENT_FINISHED (the worker), STATE_SNAPSHOT verifying
  O-->>U: SUBAGENT_STARTED sub-verify-1 reviewer, ACTIVITY_SNAPSHOT vymalo.check check-1-1-verifier (pending)
  O->>V: the review request, in a context of its own
  V-->>O: artifact verdict, then completed
  O-->>U: ACTIVITY_SNAPSHOT vymalo.check check-1-1-verifier (failed, findings)
  O-->>U: SUBAGENT_FINISHED sub-verify-1 (result passed false)
  O-->>U: ACTIVITY_SNAPSHOT vymalo.rework rework-2, SUBAGENT_STARTED (the worker, attempt 2)
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: the verifier as a subagent
  [*] --> Out: the pending vymalo.check of the verifier source (SUBAGENT_STARTED)
  Out --> Answered: a verdict, passed or failed (SUBAGENT_FINISHED with result passed)
  Out --> Abandoned: another source failed the round, the user wrote, the thread was cancelled (SUBAGENT_FINISHED with result status canceled)
  Out --> Unavailable: the thread was held and only the verifier can have caused it (SUBAGENT_ERROR verifier_failed)
  Answered --> [*]
  Abandoned --> [*]
  Unavailable --> [*]
```
