# `LocalAgents::connect`

Signature: `connect(database_url, direct_url, LocalOptions, &[LocalKind])`. Builds the pool, then calls [`postgres`](connect.md).

- The pool has `concurrency + 3` connections, separate from the orchestrator's, plus the listener. With `Some(direct_url)` it has `concurrency + 2` and a second pool of `DIRECT_CONNECTIONS`.
- Pools are `orch-pg-connect`'s (the rest of the orchestrator's connection string and TLS). `tokio-postgres` sends no startup parameter but the URL's own, so no `extra_float_digits`, which PgBouncer refuses.
- `LocalOptions.pool` (`PoolTuning`): `acquire_timeout` 30 s; `idle_timeout` and `max_lifetime` off by default (filled from `database.pool`, ADR 0112). One connection of each pool is made now. No minimum size.
- An unreachable database is a transient `LocalAgentsError`. A connection string that does not parse is refused without its text.
