# links: the lease rate limit

| Key | Type, default |
|---|---|
| `links.github.leaseRateLimit.backend` | `memory` (default), `postgres` or `redis`. `memory`: each replica counts for itself and a restart empties it. `postgres`: the orchestrator's database, table `rate_buckets`, one statement per request, a bucket forgotten two minutes after its last request. `redis`: the Redis of `redis`, one script per request, keys that expire. With `postgres` and `redis` replicas share one count. A store that cannot answer is `503`, not an allowance |
| `links.github.leaseRateLimit.redis.url` | **secret**: `redis://` or `rediss://` with user and password. Needed with `backend: redis`, refused with another. An unreachable Redis stops the process at startup naming this key |
| `links.github.leaseRateLimit.redis.cluster` | `false`; the URL is a seed node of a Redis cluster |
| `links.github.leaseRateLimit.redis.caFile` | the PEM file of the CA a `rediss://` certificate is checked against, beside the default roots. Read at startup and by `--check`: an unreadable file, or one with no PEM certificate, is refused naming the key |
| `links.github.leaseRateLimit.redis.prefix` | `orchestrator:lease:`; 1 to 100 characters, no space, control character or brace. Give the process's Redis user write access to it |
