# AG-UI binding: Outbound: log event → AG-UI (continued) (16 of 21)

[All parts](../outbound-log-event-ag-ui-continued-2.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `model_usage{job, agent, task, call, path, provider?, model, inputTokens, outputTokens, totalTokens, reasoningTokens?, cachedInputTokens?, cacheWriteInputTokens?, contextWindow?, billingId?, responseId?, toolsBytes?, toolsTokens?}` ([ADR 0056](../../../architecture/09-architecture-decisions.md)) | A model call an agent reported (`usage/v1`); a run is open | `CUSTOM{name:"vymalo.usage", value:{…the event's data, by:{kind, name}, at}, subagentRunId:<the subagent the path names while it is open, else the agent's invocation>, metadata:{"vymalo.actor"}}`. No other frame. On a thread that waits or is finished, **no frame**: usage opens no run of its own (an active thread's run is open, or opens as for any event). See [Token usage](../a-person-starts-sends-and-closes-a-session/token-usage.md#token-usage) |
