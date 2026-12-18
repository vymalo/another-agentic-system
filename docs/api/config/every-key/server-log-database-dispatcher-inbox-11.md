# The orchestrator's configuration file: Every key (12 of 15)

[All parts](../every-key.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `database.maxConnections` | ≥ 2 | `DATABASE_MAX_CONNECTIONS` | now; the **alias** of `database.pool.maxConnections` (the new name is preferred). Both set to different numbers is an error naming this key |
| `database.pool.minConnections` | `0` to the size, `0` | `DATABASE_POOL_MIN_CONNECTIONS` | now; connections the pool keeps open when idle: it opens them in the background and an idle timeout never closes below them. Above the size is an error |
| `database.pool.acquireTimeoutMs` | ≥ 1, `30000` | `DATABASE_POOL_ACQUIRE_TIMEOUT_MS` | now; how long a call waits for a connection, for the making of a new one and for the check of one it takes back, before it fails |
| `database.pool.idleTimeoutMs` | ≥ 0 (`0` is never), `0` | `DATABASE_POOL_IDLE_TIMEOUT_MS` | now; an idle connection above `minConnections` is closed after this |
| `database.pool.maxLifetimeMs` | ≥ 0 (`0` is never), `0` | `DATABASE_POOL_MAX_LIFETIME_MS` | now; an idle connection this old is closed (and one opened in its place up to the minimum); one in use is never cut |
