# orch-rate-limit-redis

`RateLimiter` over Redis: a token bucket per key, shared by every replica.

## Where it sits

An **adapter** of the `RateLimiter` port in [`orch-ports`](../ports/README.md) (ADR 0064 amendment, ADR 0009). The binary
([`orchestrator`](../../bin/orchestrator/README.md)) builds it when `links.github.leaseRateLimit.backend` is `redis`, and the
lease routes of the thread-tools surface take their count from it. The other stores are `MemoryRateLimiter` (the default) and
`PgRateLimiter` in [`orch-store-postgres`](../store-postgres/README.md).

## The client

There is no new client. The connection is `RedisStore` of `adam-request-verify` (the stream repository, feature `redis`). The
agents' signature check already uses it. It handles one node or a cluster, `rediss://` under a private CA. This crate adds the `redis` crate itself
(1.8, the version `adam-request-verify` locks) only to build the one command it runs. The lock file gains no other crate.

The port and its rules are in [`orch-ports`](../ports/src/rate_limit.rs), with the conformance macro `rate_limiter_conformance!` (16 cases). `RateLimiter::take(key, per_minute, now)` takes one token or says after how many seconds to ask again. `RateLimiter::charge(key, spec, charge, now)` is the general call: a take of several tokens, a debt bounded by minus the capacity, or a refund (the public sharing limiter uses it).

## Keys

| Key | Value |
|---|---|
| `<prefix>rl:{<key>}` | a hash with `tokens` and `ms` (the caller's millisecond of the last take). `EXPIRE` 120 seconds after each take |

The braces are a hash tag. A charge is one `EVAL` ([`CHARGE`](src/lib.rs)) of that one key, so it is atomic and, on a cluster, runs on one slot.
The refill is the caller's clock: `LEAST(capacity, tokens + elapsed * refill / 60000)`, the arithmetic of the other two adapters.

## Tests

`tests/conformance.rs` runs the shared `rate_limiter_conformance!` cases, a check of the key's time to live, and a refused connection. They
are skipped unless `ORCH_TEST_REDIS_URL` is set (the `test` job of `.github/workflows/orchestrator.yml` runs a Redis service and sets it).
