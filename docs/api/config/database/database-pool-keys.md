# Every key: database pool and statement timeout

| Key | Type, default | Replaces |
|---|---|---|
| `database.pool.minConnections` | `0` to the size, `0`; connections kept open when idle, opened in the background and never closed by the idle timeout; above the size is an error | `DATABASE_POOL_MIN_CONNECTIONS` |
| `database.pool.acquireTimeoutMs` | ≥ 1, `30000`; how long a call waits for a connection, for making a new one and for checking one it takes back | `DATABASE_POOL_ACQUIRE_TIMEOUT_MS` |
| `database.pool.idleTimeoutMs` | ≥ 0 (`0` is never), `0`; an idle connection above `minConnections` is closed after this | `DATABASE_POOL_IDLE_TIMEOUT_MS` |
| `database.pool.maxLifetimeMs` | ≥ 0 (`0` is never), `0`; an idle connection this old is closed (and one opened in its place up to the minimum); one in use is never cut | `DATABASE_POOL_MAX_LIFETIME_MS` |
| `database.statementTimeoutMs` | ≥ 0 (`0` is no limit), `30000`; every transaction sets `SET LOCAL statement_timeout`, so a statement the planner or a lock makes misbehave is canceled (`57014`) and its connection returns to the pool. A transaction-mode pooler is unaffected; the `LISTEN` connection and migrations are exempt | `DATABASE_STATEMENT_TIMEOUT_MS` |

`directUrl` is the database itself, for what a transaction-mode pooler cannot carry ([database behind a pooler](database-pooler.md)). Absent, everything uses `url`. The pool settings are in [the pool](database-pool.md).
