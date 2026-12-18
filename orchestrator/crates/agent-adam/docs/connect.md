# Connecting the server build

**`LocalAgents::postgres(pool, listen_url, LocalOptions, &[LocalKind])`** builds the agents over a `deadpool_postgres::Pool`: store `adam-store-postgres` with prefix `TABLE_PREFIX`, notifier `adam-notify-postgres` on the same prefix's channels (none when `steps` is false).

- The notifier sends `NOTIFY` on `pool` and listens on its own connection to `listen_url`, the same database (a pooled connection never receives a notification). It built with `local_only(false)`: events cross processes whatever `NOTIFY_LOCAL_ONLY` says.
- adam-rs's `adam-postgres` reads `listen_url` alone: no `PG*` variable, no password file. A `listen_url` that leaves a part to the environment (`orch-pg-connect`'s `left_to_the_environment`, such as `PGPASSWORD`) is refused as `Invalid`, naming the part.
- Fails on an invalid prefix, or a `listen_url` that does not parse.

**`LocalAgents::postgres_direct(pool, direct, direct_url, LocalOptions, &[LocalKind])`**, `DIRECT_CONNECTIONS` (2), is for a `pool` behind a transaction-mode pooler (PgBouncer). Journal queries use `pool`. The notifier (its `NOTIFY`s on `direct`, its `LISTEN` on its own connection to `direct_url`) and `migrate` use `direct`, a pool to the database itself. Adam-rs's migration holds a session advisory lock (`pg_advisory_lock(hashtext(...))`), which a pooler cannot keep, and so does `LISTEN`.

[`LocalAgents::connect`](connect-pool.md) builds the pool itself and calls `postgres`.
