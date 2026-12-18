# AG-UI binding: The agent's checks artifact (9 of 14)

[All parts](../the-agent-s-checks-artifact.md)

```mermaid
sequenceDiagram
  accTitle: Interaction: nested steps
  participant L as Event log
  participant P as Projection
  participant C as AG-UI consumer
  L->>P: agent_step start OpenCode (subagent), path []
  P-->>C: SUBAGENT_STARTED sub-step-3 (in sub-2), ACTIVITY_SNAPSHOT step-3 (@sub-2)
  L->>P: agent_step start npm test (command), path [OpenCode]
  P-->>C: ACTIVITY_SNAPSHOT step-4 (@sub-step-3)
  L->>P: agent_step end npm test, failed, "1 failed"
  P-->>C: ACTIVITY_SNAPSHOT step-4 (failed): the run goes on
  L->>P: agent_step end OpenCode, completed
  P-->>C: ACTIVITY_SNAPSHOT step-3 (completed), SUBAGENT_FINISHED sub-step-3
```
