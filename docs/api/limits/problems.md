# Limits: problems

Part of [Limits](../limits.md).

| Status | Code | When |
|---|---|---|
| 429 | `over_limit` | A message, job, thread or file is over its rule and the rule does not wait (a `pause` rule answers 429 only to a message that cannot wait). `Retry-After` is set. |
| 403 | `allowance_spent` | Tokens over a `refuse` rule. |
| 403 | `forbidden` | A caller without `admin` assigns, unassigns or lists. |
| 404 | `limits_disabled` | No `limits` section. |
| 404 | none | `unassignProfile` for a person with no profile. |
| 400 | none | `assignProfile` with a bad key or an undefined profile. |
| 503 | `limits_unavailable` | The store of assignments cannot be reached, or, under a [size](sandbox.md) or a spent [time](sandbox-time.md) rule, the agent's card cannot be read. |
