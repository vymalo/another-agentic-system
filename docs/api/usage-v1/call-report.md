# Usage: the call report

After each model call the agent sends a `TaskStatusUpdateEvent` with state `working`, **no `status.message`**, and the report in the **event's** `metadata` under the URI:

```json
"metadata": { "https://agents.vymalo.com/a2a/extensions/usage/v1": {
  "call": "c7", "stepId": "tool:call_2", "provider": "openai", "model": "glm-5.3",
  "inputTokens": 41250, "outputTokens": 812, "totalTokens": 42062,
  "reasoningTokens": 300, "cachedInputTokens": 38000, "contextWindow": 131072
}}
```

| Member | Meaning |
|---|---|
| `call` | Required. Unique in the task, 128 bytes at most. |
| `stepId` | The [steps/v1](../steps-v1.md) step the call ran under (a sub-agent's). Else the agent's own call. |
| `provider`, `model` | Labels, 128 bytes at most. `model` is required. |
| `inputTokens`, `outputTokens`, `totalTokens` | Required, AG-UI `TokenUsage` accounting. `totalTokens` is their sum. |
| `reasoningTokens`, `cachedInputTokens`, `cacheWriteInputTokens` | Parts of output or input, never additions. |
| `contextWindow` | The model's window in tokens. Absent: no fullness gauge. |
| `billingId`, `responseId`, `toolsBytes`, `toolsTokens` | Optional: [call ids and tool size](call-ids.md). |
| `urgency` | Only when the call asked for more than the stream: see [urgency](urgency.md). |

Every count is an integer from 0 to 9007199254740991, `41250.0` included. A missing required member, a count out of range or fractional (`41250.5`), or a wrong `totalTokens` makes the report **invalid**: dropped and counted. A call with no provider usage is reported with zeros.
