# orch-rate-limit-redis

`RateLimiter` over Redis: a token bucket per key, shared by every replica. An adapter of the `RateLimiter` port in [`orch-ports`](../ports/README.md) (ADR 0064 amendment, ADR 0009). The [binary](../../bin/orchestrator/README.md) builds it when `links.github.leaseRateLimit.backend` or `sharing.rateLimit.backend` is `redis`, and the thread-tools lease routes take their count from it. The others are `MemoryRateLimiter` (default) and `PgRateLimiter` in [`orch-store-postgres`](../store-postgres/README.md).

**The client.** There is no new client: the connection is `RedisStore` of `adam-request-verify` (feature `redis`), which the agents' signature check already uses. It serves one node or a cluster, and `rediss://` under a private CA. This crate adds the `redis` crate itself (1.8, the version `adam-request-verify` locks) only to build its one command. The lock file gains nothing else. The port and its rules are in [`orch-ports`](../ports/src/rate_limit.rs) with `rate_limiter_conformance!` (8 cases). `RateLimiter::take(key, per_minute, now)` takes one token or says after how many seconds to ask again.

See: [Keys and tests](docs/keys.md).
