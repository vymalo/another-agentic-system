# Why some connections stay direct

*Verified 2026-10-28.*

- **`LISTEN`.** PgBouncer lists `LISTEN` as never supported in transaction pooling. Against PgBouncer 1.22.0 a listener taken from a pooled pool believes it is attached and hears nothing (`got packet 'A' from server when not linked`). A `NOTIFY` is one statement and pools fine.
- **The migration lock.** `sqlx-postgres` 0.9.0 takes `pg_advisory_lock($1)` and releases it with `pg_advisory_unlock`; `orch-pg-migrate` takes the same lock. Against PgBouncer 1.22.0, eight replicas migrating through a pooled pool race. A migration runs twice and fails (`column ... already exists`), or a lock is left on a server connection nobody owns. So each replica migrates on one connection of its own to `directUrl`, closed when done.

**Safe through a pooler:** every other lock is transaction-scoped (`pg_advisory_xact_lock`) and every setting is `SET LOCAL`, `set_config(.., true)` or `SET TRANSACTION`. `database.statementTimeoutMs` is one of them. This was checked by reading every `advisory`, `SET` and `set_config` in `orchestrator/crates` and `bin`. The checks also ran `orch-store-postgres`, `orch-secrets-pg` and the binary's Postgres tests through PgBouncer in transaction mode (`orchestrator.yml`, job `pooler`).
