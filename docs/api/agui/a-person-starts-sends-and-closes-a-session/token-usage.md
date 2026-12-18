# AG-UI binding: A person starts, sends and closes a session (4 of 13)

[All parts](../a-person-starts-sends-and-closes-a-session.md)

## Token usage

**Built** (2026-10-09, [ADR 0056](../../../architecture/09-architecture-decisions.md), the extension
[`usage-v1.md`](../../usage-v1.md)). An agent that lists `usage/v1` reports the tokens of each model call and its task's totals; the
log keeps them as `model_usage` and `model_usage_total` and the consumer reads them as two `CUSTOM` events and the run's
`usage`. Token counts are not the transcript: no message, no activity.

```mermaid
sequenceDiagram
  accTitle: Interaction: token usage
  participant A as Agent (usage/v1)
  participant O as Orchestrator
  participant U as AG-UI consumer
  A-->>O: working, call report c1 (no message)
  O-->>U: CUSTOM vymalo.usage (subagentRunId sub-2, by agent)
  A-->>O: working, call report c2, stepId tool:c2 (a sub-agent step that is open)
  O-->>U: CUSTOM vymalo.usage (subagentRunId sub-step-4, by subagent Researcher)
  A-->>O: completed (no totals on the update)
  O->>A: GetTask (the totals are in the task's metadata)
  A-->>O: Task {metadata: totals}
  O-->>U: CUSTOM vymalo.usage_total, then SUBAGENT_FINISHED, STATE_SNAPSHOT, RUN_FINISHED usage [the totals]
```
