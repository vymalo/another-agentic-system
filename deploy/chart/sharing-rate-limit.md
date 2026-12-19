# The sharing rate limit in the chart

`sharing.rateLimit` renders `sharing.rateLimit` of the orchestrator's configuration (sys#1084, [the keys](../../docs/api/config/data/sharing-limits.md)). It sets where the public routes keep their request buckets.

Off by default: with an empty `backend` no `rateLimit` key is written, and the orchestrator's own limits and `memory` stand. A `backend` needs `sharing.mode: public`. The orchestrator refuses it otherwise, and so does the render.

| Value | Renders | Rule |
|---|---|---|
| `backend` | `rateLimit.backend` | `memory`, `postgres` or `redis`. Empty: not written |
| `redis.urlProperty` | `redis.url` | The AWS property, mounted as a file. Needed with `redis`. Never a value |
| `redis.cluster`, `redis.prefix` | the same keys | Only with `backend: redis`. `null` is not written |
| `redis.caConfigMap` (`name`, `key`) | `redis.caFile` | A ConfigMap key with the PEM CA of a `rediss://` server. Mounted at `/run/secrets/sharing-redis-ca` |

It has the same shape as [the lease limiter](links-github.md). Layer `tests/sharing.values.yaml` and `tests/sharing-redis.values.yaml` to try it. `tests/golden/sharing-rate-limit-redis.yaml` holds the rendered section.
