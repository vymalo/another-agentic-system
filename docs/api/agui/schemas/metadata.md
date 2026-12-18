# Metadata keys

| Where | Key | Shape |
|---|---|---|
| Any attributed event (`TEXT_MESSAGE_START`, `ACTIVITY_SNAPSHOT`, `SUBAGENT_STARTED`) | `metadata["vymalo.actor"]` | `{type: "user" \| "agent" \| "system", name, revision?}`; `revision` is the ADR 0008 echo |
| A session's `SUBAGENT_STARTED` (ADR 0072) | `metadata["vymalo.childThread"]`, `["vymalo.session"]` | The child thread's id (a UUID) and the agent's id of the session, beside `vymalo.actor` and `vymalo.at` ([sessions](../steps/sessions.md)) |
| `RUN_ERROR` | `metadata["vymalo.problem"]` | `{type, title, detail?}` |
| `CUSTOM` `vymalo.usage` (ADR 0056) | `value` | `{job, agent, task, call, path, provider?, model, inputTokens, outputTokens, totalTokens, reasoningTokens?, cachedInputTokens?, cacheWriteInputTokens?, contextWindow?, billingId?, responseId?, toolsBytes?, toolsTokens?, by: {kind: "agent" \| "subagent" \| "ask", name}, at}` ([usage](../steps/usage.md)) |
| `CUSTOM` `vymalo.usage_total` | `value` | `{job, agent, task, path?, totals: [TokenUsage], sandbox?: {environment: "kubernetes" \| "local" \| "devcontainer", usage?: [{cpuMillis?, memoryBytes?, commands, milliseconds}]}, by, at}` |
