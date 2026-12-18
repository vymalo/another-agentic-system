# Run refusals: access, state and limits

| Status | When |
|---|---|
| 401 | No edge identity |
| 403 | The caller's roles lack `thread.write`, or do not name the agent for `agent.invoke` (`code: forbidden`); their roles grant nothing (`code: no_access`). Also the [prompt signature](../props/signature-check.md) refusals |
| 404 | The `agentId` is not listed (not in the deployment's own list, and the registry answered without it). The thread belongs to someone else, or its id collides with another owner's: indistinguishable from one that does not exist. With `vymalo.fork`, `from` is not the caller's or does not exist |
| 409 | [Conflicts](refusals-conflict.md) |
| 429 | `code: over_limit`: a `messages` rule of the `limits` section (`messages_per_minute`, `messages_per_hour`, `messages_per_day`) or another limit of [the limits](../../limits.md). `limit` names it, `inUse` and `max` give usage and value, `Retry-After` says when the oldest message leaves the window. Nothing was written and no agent asked (ADR 0081) |
| 502 / 503 | The agent's card cannot be read to validate a release. The store is unavailable or the thread is contended (`Retry-After`). The registry cannot say whether the `agentId` or a mentioned agent exists (503, `Retry-After`; never a 404 or 422 while it is down, ADR 0022) |

