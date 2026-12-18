# What the pooler must be

- `pool_mode = transaction` (session mode needs none of this; statement mode breaks transactions).
- `max_prepared_statements` above 0, which needs **PgBouncer 1.21.0 (2023-10-16) or later** (changelog: "Add support for protocol-level named prepared statements"). Drivers cache named prepared statements per connection (`tokio-postgres` names them `s0`, `s1`, ...; sqlx `sqlx_s_1`, ...), and the setting lets PgBouncer keep them across server connections. With 0, two clients' first statements collide (`prepared statement "sqlx_s_1" already exists`, SQLSTATE 42P05; *verified 2026-10-28* against PgBouncer 1.22.0 with sqlx; *unverified* with `tokio-postgres`' names). CI runs 200.
- No startup option in either URL (`options=-c ...`): PgBouncer refuses those it does not track. The orchestrator does not send `extra_float_digits` either (sqlx's default), which PgBouncer 1.22.0 refuses, so `ignore_startup_parameters` needs no entry.

The chart can deploy one: a CloudNativePG `Pooler` in transaction mode with `max_prepared_statements` set. The orchestrator's `url` is the pooler and its `directUrl` is the cluster's `-rw` Service ([chart README](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#scaling-the-database-issue-290)). It is off by default and its kind end-to-end had not run when this was written.

**Not proven:** other poolers (Pgpool-II, Supavisor), PgBouncer versions other than 1.22.0 and 1.26.1, and real load: the suites run a few connections and measure nothing.
