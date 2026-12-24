# Limits: sandbox size

Part of [Limits](../limits.md). `sandboxCpu` and `sandboxMemory` cap the size of **one run's** sandbox. They cap the command container's limits, not requests, totals or use. The time a person may use is [`sandboxTime`](sandbox-time.md).

| Resource | `max` | `limit` in the problem |
|---|---|---|
| `sandboxCpu` | millicores | `sandbox_cpu_millis` |
| `sandboxMemory` | bytes | `sandbox_memory_bytes` |

They take no `window`, and `onExceed: refuse` only. [Which rule wins](rule.md) is as for every resource.

## What a rule does

The agent declares its size on its [card](../usage-v1/card.md). For an agent that declares nothing, the operator may state it in [`agents[].sandbox`](../config/agents/agents.md). A card that declares wins.

| Declared | A rule for that resource |
|---|---|
| none, or a limit at most `max` | passes |
| a limit over `max` | 429 `over_limit` |
| `kubernetes` without that limit | 429, no `inUse` |
| `local`, nothing, or unreadable | 429, no `inUse` |
| the card cannot be read | 503 `limits_unavailable` |

With no sandbox rule, no card is read for it and nothing changes.

## When it is checked

- Before a message, a click, an approval, a new thread, a fork, an import or a helper session writes anything.
- A person's own agent is made or woken first, so a refusal may follow that; it sends the agent no message.
- A helper session's thread keeps its parent's caps, also one the agent starts.
- The job keeps the caps. Asked agents, team members and the verifier are checked before they are sent anything.
- A card never read before may give a 503 once; a retry reads it.
- Webhook runs carry no roles, so role rules do not bind them, as for every limit.
