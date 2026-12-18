# The orchestrator's configuration file: The internal listener (the run routes) (17 of 19)

[All parts](../the-internal-listener-the-run-routes.md)

#### The pool

*The owner, 2026-11-28: "we need external control over the db-pool for better scaling."* The pool on `database.url` takes five settings under `database.pool` (the rows above); each has a variable, `DATABASE_POOL_*`, and the chart writes them from `orchestrator.database.pool.*` into the file. Nothing changes until a deployment sets one: the defaults are the pool's behaviour before they existed (10 connections, a 30 s wait, no minimum, no idle timeout, no lifetime). A bad value stops the process at start (exit 78) naming the key; the URLs are never in a message.

| Setting | What it becomes |
|---|---|
| `maxConnections` | deadpool's `max_size` |
| `acquireTimeoutMs` | deadpool's `wait_timeout`, `create_timeout` and `recycle_timeout`, all three (the wait for a free connection, the making of a new one, and the empty query that checks a connection before it is handed out again) |
| `minConnections`, `idleTimeoutMs`, `maxLifetimeMs` | **not in deadpool**: a task of the pool (`orch-pg-connect`, `PoolSettings`), started only when one of the three is set |
