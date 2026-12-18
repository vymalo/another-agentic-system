# Tests against Postgres

These need `ORCH_TEST_DATABASE_URL` and are skipped without it. Each test gets its own database, dropped after, and the next run drops any a killed run left.

- `a_history_sqlx_wrote_is_continued`: the history is written with sqlx's own statements (quoted from `sqlx-postgres` 0.9.0). This runner does nothing on it, then applies only the new migrations, including a `CREATE INDEX CONCURRENTLY` outside a transaction. Sqlx's two history reads then find no dirty row and its checksums.
- `the_history_is_checked_before_anything_runs`: the three refusals fire first. A failed migration leaves no row and none of its work, and the lock is free after each.
- `the_lock_is_sqlx_s_lock`: while a session holds sqlx's lock, the server shows this runner waiting for it. It runs once the lock is released.
- `a_server_below_the_floor_is_refused_before_any_ddl`: with the floor one above the server's version, `ServerTooOld` names both numbers at once, even while another session holds the lock. No history or migration table exists afterwards. At the server's own version the migrations apply.
