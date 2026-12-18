# The orchestrator's configuration file: The internal listener (the run routes) (13 of 19)

[All parts](../the-internal-listener-the-run-routes.md)

- **`LISTEN`.** PgBouncer's own feature map lists `LISTEN` as never supported in transaction pooling (pgbouncer.org/features.html). Observed against PgBouncer 1.22.0: a listener taken from a pooled pool believes it is attached and hears nothing, and PgBouncer logs `got packet 'A' from server when not linked`. A `NOTIFY` is a single statement and pools fine.
- **The migration lock.** `sqlx-postgres` 0.9.0 takes `SELECT pg_advisory_lock($1)` and releases it with `pg_advisory_unlock` (`src/migrate.rs`, read at 0.9.0), and `orch-pg-migrate`, which the thread store and the secret store migrate with since sys#382 E1, takes the same lock (`crates/pg-migrate`). Observed against PgBouncer 1.22.0: eight replicas migrating through a pooled pool race, so a migration runs twice and fails (`column ... already exists`) or a lock is left held on a server connection nobody owns, which would stop the next replica's migration. Each replica's migration therefore runs on one connection of its own to `directUrl`, closed when it is done.
