# The floor: PostgreSQL 18 (ADR 0107 decision 4)

The first statement of a run reads the server's `server_version_num`, before the lock and before the history table is created. A server below `MIN_SERVER_VERSION` (`180000`, PostgreSQL 18.0) is refused with `MigrateError::ServerTooOld { found, required }`, whose text names both versions as people write them (`17.6`, `18.0`) and nothing else. Nothing else is sent, so a database is never half-migrated by a build whose migrations need a newer server.

`Migrator::with_min_server_version(n)` moves the floor for a test that proves the refusal on a server at or above it. It is `#[doc(hidden)]` and test-only; a crate migrates with the default.

A session lock needs one session: run it on a connection to the database itself, never through a transaction-mode pooler (PgBouncer). A run cancelled (its future dropped by a timeout or shutdown) keeps the lock until its connection closes: drop that client rather than reusing it.
