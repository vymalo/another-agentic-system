# The pool

`PgOptions::pool(max_size, wait)`. `deadpool-postgres`, at most `max_size` connections (at least one) made on demand, each checked with an empty query before reuse (sqlx's `test_before_acquire`). `wait` bounds a wait for a free connection, the making of a new one and that check. So a half-open socket cannot hang a call (sqlx's `acquire_timeout`). `connect()` makes one connection. An error that ends it is logged (`tracing`, warn).

**`pool_with(&PoolSettings, &tasks)`** has every knob (`database.pool`, [ADR 0112](../../../../docs/architecture/09-architecture-decisions.md)): `max_size`, `acquire_timeout` (deadpool's wait, create and recycle timeouts), and the three deadpool lacks: `min_idle`, `idle_timeout`, `max_lifetime`.

- One task per pool keeps those three, started only when one is set (it needs a running Tokio runtime, or the call is `ConnectError::Pool`).
- Every pass (a quarter of the shorter timeout, 100 ms to 30 s) it `Pool::retain`s away idle connections past their lifetime. It does the same for those idle longer than the idle timeout, keeping `min_idle`. Opens connections up to the minimum. A connection in use is never cut. The task ends at its next pass after the pool closes. (Verified 2026-11-28 on `deadpool` 0.13.1, `deadpool-postgres` 0.14.2.)
- `PoolSettings::evicts` is the pure decision, tested without a server. The rest of `tests/pool_settings.rs` needs `ORCH_TEST_DATABASE_URL`.
