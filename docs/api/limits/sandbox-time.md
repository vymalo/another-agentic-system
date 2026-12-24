# Limits: sandbox time

Part of [Limits](../limits.md). `sandboxTime` caps the seconds a person's commands run in sandboxes, in a UTC calendar day or month.

```yaml
limits:
  rules:
    - { resource: sandboxTime, window: day, max: 14400 }
    - { resource: sandboxTime, window: month, max: 180000 }
```

| `window` | `limit` in the problem | `Retry-After` |
|---|---|---|
| `day` | `sandbox_seconds_per_day` | until the next UTC midnight |
| `month` | `sandbox_seconds_per_month` | until the next UTC month |

`onExceed` is `refuse` only. [Which rule wins](rule.md) is as for every resource.

## What a rule does

While time is left, nothing is refused. Once it is spent, the answer depends on what the agent [declares](sandbox.md):

| Declared | Time spent |
|---|---|
| `none` | passes: the agent runs no command |
| anything else, or nothing | 429 `over_limit` |
| the card cannot be read | 503 `limits_unavailable` |

So state `none` in [`agents[].sandbox`](../config/agents/agents.md) for a chat agent whose card says nothing.

The [moments of the check](sandbox.md#when-it-is-checked) are those of the size rules. Asked agents, team members and the verifier are held to it too, against the time the thread's owner used.

## What counts

- The time of commands, summed: two at once count twice. See [what the figures count](../usage-v1/sandbox-counting.md).
- An agent reports its time when a task ends or pauses. A running task can go past the limit, and the next one is refused.
- All of a task's time counts on one day (UTC): the day of its latest report.
- A sandbox that measures nothing (`local`) adds nothing.
