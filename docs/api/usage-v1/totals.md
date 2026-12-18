# Usage: the totals

When the task reaches a terminal state (`completed`, `failed`, `canceled`, `rejected`) or an interrupted one (`input-required`, `auth-required`), the agent sets the **task's** `metadata` under the URI. The status update that ends the task carries **none**: a streaming client fetches the task (`GetTask`), or reads a `Task` snapshot (a poll, the first frame of `SubscribeToTask`).

```json
"metadata": { "https://agents.vymalo.com/a2a/extensions/usage/v1": {
  "totals": [
    {"provider": "openai", "model": "glm-5.3", "inputTokens": 512000, "outputTokens": 9100,
     "totalTokens": 521100, "reasoningTokens": 2400, "cachedInputTokens": 470000}
  ]
}}
```

One entry per provider and model, in the AG-UI `TokenUsage` shape, covering every call the task made, sub-agents' included, at most 32 entries. After `input-required` the totals cover all calls so far: the latest is kept, not summed.

The totals are the record: they hold when a dropped stream lost reports. They may be **lower** than the sum of the reports: an agent leaves out what it could not keep (adam-rs ADR 0032).

**Unknown members are ignored.** The object has `totals` (required) and `sandbox` ([section 5](5-the-sandbox.md#5-the-sandbox), optional). A client reads the members it knows and ignores the rest: a member added later is not a new version. Removing a member or changing its meaning is a `v2` URI ([ADR 0008](../../architecture/09-architecture-decisions.md)).

The [client kind](client-kind.md) is the orchestrator's, never the agent's.
