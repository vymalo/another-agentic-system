# The orchestrator's configuration file: Every key (11 of 15)

[All parts](../every-key.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `log.filter` | the `tracing-subscriber` `EnvFilter` grammar (`info`, `orch_app=debug,warn`), `info` (`rmcp=off` is added unless the filter names `rmcp`, [`orch-log-filter`](../../../../orchestrator/crates/log-filter/README.md)) | `RUST_LOG` (still wins, deprecated, until the hard cutover) | now. What `RUST_LOG` says, in the file: a deployment that tuned `RUST_LOG` moves the same text here |
| `database.url` | **secret** (required) | `DATABASE_URL` | now |
| `database.directUrl` | **secret**, none; never the same text as `database.url` (exit 78 naming the key) | `DATABASE_DIRECT_URL` | now; [Database behind a pooler](../the-internal-listener-the-run-routes/database-behind-a-pooler.md#database-behind-a-pooler). The database itself, for what cannot go through a transaction-mode pooler: the migrations at boot, the `LISTEN` connection and the commands that open the database. Absent: everything uses `database.url`, as before |
| `database.pool.maxConnections` | ≥ 2, `10` | `DATABASE_POOL_MAX_CONNECTIONS` | now; [The pool](../the-internal-listener-the-run-routes/the-pool.md#the-pool). The most connections the pool on `database.url` holds |
