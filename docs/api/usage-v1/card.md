# Usage: the card and activation

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/usage/v1",
 "description": "Reports the tokens of each model call and the task's totals.",
 "required": false}
```

Listed exactly (no other version, trailing slash or case). No `params`.

The orchestrator names the URI in the `A2A-Extensions` header of `SendStreamingMessage` and `SubscribeToTask`, and in `message.extensions`, only when the live card lists it. The agent sends call reports **only** on a request that activated it. The totals are written to the task either way: they are data on the task, read by a poll too.

## The flow

1. The agent calls the model, then sends a `working` update whose event metadata holds the call report. The orchestrator logs `model_usage` and projects `vymalo.usage`.
2. A call inside a sub-agent step names it by `stepId`, and is projected under that sub-agent.
3. When the task ends, the update carries **no totals**. The orchestrator calls `GetTask`, reads the totals from the task's metadata, logs `model_usage_total` and projects `vymalo.usage_total` and `RUN_FINISHED.usage`.
