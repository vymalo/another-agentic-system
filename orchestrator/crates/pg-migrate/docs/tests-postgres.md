# Tests against Postgres

Run with (`ORCH_TEST_DATABASE_URL`, skipped without it; a database each, dropped after, and the next run drops those a killed run left):

  - `a_history_sqlx_wrote_is_continued`: the history written with sqlx's own statements (quoted from `sqlx-postgres` 0.9.0); this runner is a no-op on it, then applies only new ones (a `CREATE INDEX CONCURRENTLY` outside a transaction among them); sqlx's two history reads find no dirty row and sqlx's checksums in what this wrote.
  - `the_history_is_checked_before_anything_runs`: the three refusals; a failed migration leaves no row and none of its work; the lock is free after each.
  - `the_lock_is_sqlx_s_lock`: while a session holds sqlx's lock, the server shows this runner waiting for it, then it runs once released.
  - `a_server_below_the_floor_is_refused_before_any_ddl`: with the floor one above the server's version, `ServerTooOld` with both numbers at once although another session holds the lock, and no history or migration table exists after; at the server's own version the migrations apply.
