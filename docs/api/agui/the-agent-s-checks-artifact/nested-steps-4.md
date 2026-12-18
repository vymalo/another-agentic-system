# AG-UI binding: The agent's checks artifact (10 of 14)

[All parts](../the-agent-s-checks-artifact.md)

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: nested steps
  [*] --> Open: start of a sub-agent step (SUBAGENT_STARTED, the activity)
  Open --> Open: update (the activity again)
  Open --> Ended: end completed (SUBAGENT_FINISHED), failed (SUBAGENT_ERROR step_failed), canceled (SUBAGENT_FINISHED canceled)
  Open --> Canceled: the invocation closes first (the activity says canceled, SUBAGENT_FINISHED canceled)
  Open --> Suspended: the invocation suspends (SUBAGENT_FINISHED suspended); its later events only say its activity again
  Suspended --> Ended: the end arrives in a later run (the activity only)
  Suspended --> Canceled: the invocation closes for good (the activity says canceled)
  Ended --> [*]
  Canceled --> [*]
```

| Log event | Frames |
|---|---|
| `agent_step{phase:start, kind:subagent}` | `SUBAGENT_STARTED{subagentRunId:"sub-step-<seq>", name:label, parentSubagentRunId:<enclosing>, metadata:{"vymalo.actor"}}` → the step's `vymalo.step` snapshot (attributed to the **enclosing** subagent: it is the step of the one that runs it) |
| `agent_step{start}` of another kind; any `update` | The `vymalo.step` snapshot, `replace:true`, the same `messageId` for every event of the step. Its children carry the step's own `subagentRunId` |
