# The pool

The pool on `database.url` takes five settings under `database.pool` ([keys](database-keys.md)). Each has a variable `DATABASE_POOL_*` and the chart writes them from `orchestrator.database.pool.*`. Nothing changes until a deployment sets one. The defaults are the pool's earlier behaviour: 10 connections, a 30 s wait, no minimum, no idle timeout, no lifetime. A bad value stops the process at start (exit 78) naming the key. The URLs are never in a message.

| Setting | What it becomes |
|---|---|
| `maxConnections` | deadpool's `max_size` |
| `acquireTimeoutMs` | deadpool's `wait_timeout`, `create_timeout` and `recycle_timeout` (the wait for a free connection, the making of a new one, the empty query that checks one before it is handed out again) |
| `minConnections`, `idleTimeoutMs`, `maxLifetimeMs` | **not in deadpool**: a task of the pool (`orch-pg-connect`, `PoolSettings`), started only when one of the three is set |
