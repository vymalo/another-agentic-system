---
sidebarTitle: "0112 · The database pool from outside"
---

# ADR 0112 — The database pool is set from outside, with the same names in every backend

- **Status:** **Accepted (2026-11-28).** The owner's decision of 2026-11-28: *"we need external control over the db-pool for better scaling. All backends should know how to configure that."* The contract (the keys, the variables, the bounds and what "pooler-ready" means) is the same for every backend that opens PostgreSQL; this repository's orchestrator is its reference implementation. It amends [ADR 0076](0076-the-orchestrator-as-a-library-in-an-application.md) (the pool is `orch-pg-connect`'s, on `tokio-postgres` and `deadpool-postgres`) and the pooler work of issue #290 (`database.directUrl`).

## Context

The orchestrator already took `database.url`, `database.directUrl` (the database itself, for the migrations, the `LISTEN` connection and the commands, behind a transaction-mode pooler), `database.maxConnections` and `database.statementTimeoutMs`. It could not be tuned further: the wait for a connection, the making of one and the check of one were one hard-coded 30 s, a connection lived until the database closed it, and there was no minimum. The chart exposed neither the size nor the statement bound, and refused its CloudNativePG `Pooler` with `database.external.enabled`, which is how a deployment that shares a cluster runs, so such a deployment had no way to point the orchestrator at a pooler of its own.

## Decision

1. **The keys.** `database.pool.maxConnections`, `minConnections`, `acquireTimeoutMs`, `idleTimeoutMs` and `maxLifetimeMs`, with the variables `DATABASE_POOL_MAX_CONNECTIONS`, `_MIN_CONNECTIONS`, `_ACQUIRE_TIMEOUT_MS`, `_IDLE_TIMEOUT_MS` and `_MAX_LIFETIME_MS`. The defaults are the pool's behaviour before: 10, 0, 30000, 0 (never), 0 (never). `database.maxConnections` stays as an alias of `database.pool.maxConnections` (`DATABASE_MAX_CONNECTIONS` of the variable), the new name is preferred, and the two set to different numbers are an error naming the alias.
2. **Validated at start.** A size below 2, an acquire timeout below 1, a minimum above the size and a negative number stop the process (exit 78) naming the key and never a URL.
3. **What deadpool does and does not do** (*verified 2026-11-28* in the sources of `deadpool` 0.13.1 and `deadpool-postgres` 0.14.2): it has `max_size` and the three timeouts `wait`, `create` and `recycle`, and nothing for a minimum, an idle timeout or a lifetime. `acquireTimeoutMs` becomes all three timeouts. The other three are kept by a task of `orch-pg-connect` (`PoolSettings`), built on `Pool::retain` (which sees idle connections and their `Metrics`: `age()` and `last_used()`) and on `get`: every pass closes the idle connections past their lifetime, closes those idle for longer than the idle timeout while the minimum is kept, and opens connections up to the minimum. A connection in use is never cut. The task exists only when one of the three is set, so a deployment that sets none runs deadpool as it was. A non-zero minimum is therefore **honoured**, not refused.
4. **The statement bound** stays `database.statementTimeoutMs`, a `SET LOCAL` in each transaction, never a startup option (PgBouncer drops those). Its variable `DATABASE_STATEMENT_TIMEOUT_MS` now also reaches a configuration read from a file (the table of variables lacked it).
5. **The in-process agents' pool** (`agent-local`) is a pool of its own, sized from `agents.localConcurrency`; it takes the acquire timeout, the idle timeout and the lifetime from the same keys, and neither the size nor the minimum.
6. **The chart** writes `orchestrator.database.pool.*` and `orchestrator.database.statementTimeoutMs` into the configuration **only when set** (the default render is unchanged and the pinned image need not know them), refuses numbers out of range, and lets `database.external` name two keys of its Secret: `uriKey` (the pooled URL) and the new `directUriKey` (the database itself, mounted as `direct-uri` and written as `database.directUrl`). The chart makes no pooler for an external database.

## Consequences

- A deployment can bound its connections per replica and per pooler without a new image, and an external database behind its own PgBouncer works with `directUrl`.
- The idle timeout and lifetime are as exact as the pass (a quarter of the shorter of the two, 100 ms to 30 s), and a minimum is opened in the background, so a pool is not warm before the first pass. A pool that needs the task must be built inside a Tokio runtime.
- The task ends at its next pass after the pool is closed; a pool that is dropped without being closed leaves its task until then. The orchestrator closes its pools.
- Other backends reuse the names; a backend whose library has no knob says so and refuses a non-zero value, as the contract requires.
- *Not built here:* the pooler end-to-end with the new settings under load (CI's `pooler` job and `pooler-e2e.yml` exercise the default pool).
