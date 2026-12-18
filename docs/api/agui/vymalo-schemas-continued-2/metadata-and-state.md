# AG-UI binding: vymalo.* schemas (continued) (3 of 11)

[All parts](../vymalo-schemas-continued-2.md)

### Metadata and state

| Where | Key | Shape |
|---|---|---|
| Any attributed event (`TEXT_MESSAGE_START`, `ACTIVITY_SNAPSHOT`, `SUBAGENT_STARTED`) | `metadata["vymalo.actor"]` | `{type: "user" \| "agent" \| "system", name, revision?}`; `revision` is the ADR 0008 echo |
| A session's `SUBAGENT_STARTED` (ADR 0072) | `metadata["vymalo.childThread"]`, `metadata["vymalo.session"]` | The child thread's id (a UUID) and the agent's id of the session, beside `vymalo.actor` and `vymalo.at`. [Child sessions as subagents](../asked-agents-as-subagents/child-sessions-as-subagents.md#child-sessions-as-subagents) |
| `RUN_ERROR` | `metadata["vymalo.problem"]` | `{type, title, detail?}` |
| `CUSTOM` `vymalo.usage` (ADR 0056) | `value` | `{job, agent, task, call, path, provider?, model, inputTokens, outputTokens, totalTokens, reasoningTokens?, cachedInputTokens?, cacheWriteInputTokens?, contextWindow?, billingId?, responseId?, toolsBytes?, toolsTokens?, by: {kind: "agent" \| "subagent" \| "ask", name}, at}`. [Token usage](../a-person-starts-sends-and-closes-a-session/token-usage.md#token-usage) |
| `CUSTOM` `vymalo.usage_total` (ADR 0056) | `value` | `{job, agent, task, path?, totals: [TokenUsage], sandbox?: {environment: "kubernetes" \| "local" \| "devcontainer", usage?: [{cpuMillis?, memoryBytes?, commands, milliseconds}]}, by, at}` |
