# AG-UI binding: Run binding (8 of 8)

[All parts](../run-binding.md)

| Status | When |
|---|---|
| 429 | `code: over_limit`: the caller reached a `messages` rule of the `limits` section (`messages_per_minute`, `messages_per_hour`, `messages_per_day`) or another limit named in [the limits](../../limits.md); `limit` names it, `inUse` and `max` give the usage and the value, and `Retry-After` says when the oldest message of the window leaves it. Nothing was written and no agent was asked ([ADR 0081](../../../architecture/09-architecture-decisions.md)) |
| 502 / 503 | The agent's card cannot be read to validate a release; the store is unavailable or the thread is contended (`Retry-After`); the agent registry cannot say whether the `agentId` exists, or whether a mentioned agent does (503, "the agent registry is unreachable", `Retry-After`: never a 404 or a 422 while the registry is down, ADR 0022) |
