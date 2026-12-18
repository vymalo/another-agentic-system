# The orchestrator's configuration file: links (3 of 6)

[All parts](../links.md)

| Key | Type, default | When |
|---|---|---|
| `links.github.leaseRateLimit.backend` | `memory` (default), `postgres` or `redis`. `memory`: each replica counts for itself, and a restart empties the count. `postgres`: the orchestrator's own database, table `rate_buckets`, one statement per request, a bucket forgotten two minutes after its last request. `redis`: the Redis of `redis`, one script per request, keys that expire. With `postgres` and `redis` the replicas share one count. A store that cannot answer is `503`, not an allowance | now |
| `links.github.leaseRateLimit.redis.url` | **secret**. `redis://` or `rediss://` with the user and password. Needed with `backend: redis`, refused with another backend. A Redis that cannot be reached stops the process at startup, naming this key | now |
| `links.github.leaseRateLimit.redis.cluster` | `false`. The URL is a seed node of a Redis cluster | now |
| `links.github.leaseRateLimit.redis.caFile` | The PEM file of the CA a `rediss://` server's certificate is checked against, beside the default roots. Absent: the default roots | now |
| `links.github.leaseRateLimit.redis.prefix` | `orchestrator:lease:`. 1 to 100 characters, no space, control character or brace. Give the Redis user of this process write access to it | now |
