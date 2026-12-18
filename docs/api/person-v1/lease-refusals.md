# Identity: lease refusals

Part of [the identity extension (v1)](../person-v1.md), [the lease](the-lease.md).

| Status | `code` | When |
|---|---|---|
| 401 | none | no lease key, or one no agent has |
| 429 | `rate_limited` | the key made more than `links.github.leaseRatePerMinute` requests in a minute; `Retry-After` is set |
| 403 | `lease_refused` | the assertion or handle is refused, the thread is unknown or another agent's, or `sub` is not the owner's for that agent |
| 409 | `job_over` | the job is not the thread's current one, or the thread is finished |
| 404 | `not_linked` | the person never linked an account, or unlinked |
| 409 | `needs_relink` | the person must authorize again, or GitHub refused the refresh |
| 503 | `provider_unavailable` | GitHub could not be reached to refresh. The link stays. `Retry-After` is set |
| 503 | `links_unavailable`, `temporarily_unavailable` | a store could not answer. `Retry-After` is set |

An agent that is refused must refuse the person's work. It must never fall back to another credential.

See [the rate limit](lease-rate-limit.md) and [limits](lease-limits.md).
