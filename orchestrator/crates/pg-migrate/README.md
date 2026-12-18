# orch-pg-migrate

Applies a crate's Postgres migrations on `tokio-postgres` and continues the history sqlx kept, so the orchestrator can leave `sqlx` (ADR 0076, E1) without a migration step: a database sqlx migrated is a no-op here, and a process of the build before (still on sqlx) and one of this build never migrate at once.

```rust
let migrator = orch_pg_migrate::Migrator::new(
    "_orch_secrets_pg_migrations",
    orch_pg_migrate::migrations!("migrations": "0001_user_secrets.sql")?,
)?;
migrator.run(&mut client).await?; // a tokio_postgres::Client to the database itself
```

`migrations!` names each file (its text is in the binary; a missing file fails the build). A crate's test checks its list against the directory, or a file added there would never run:

```rust
migrator.check_directory(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations"))).unwrap();
```

`MigrateError`: `FileName`, `TableName`, `DuplicateVersion` (a crate's mistake); `ServerTooOld`; the three refusals (`Dirty`, `VersionMissing`, `VersionMismatch`); `Execute { version, source }` when a migration's SQL fails (its transaction rolled back); `Database` for the connection, lock or a bookkeeping statement.

- [What it keeps from sqlx 0.9](docs/sqlx.md)
- [The floor: PostgreSQL 18](docs/floor.md)
- [Tests](docs/tests.md), [against Postgres](docs/tests-postgres.md)
