# Why its own history table

`sqlx` records applied migrations in `_sqlx_migrations` and refuses to start when a version there is not among those it was built with (`VersionMissing`). If this crate and `orch-store-postgres` shared the table, each would see the other's versions as unknown and both would number from 1. So this crate records in its own table, through [`orch-pg-migrate`](../../pg-migrate/README.md)'s `Migrator::new(MIGRATIONS_TABLE, migrations!("migrations": "0001_user_secrets.sql"))`. It continues the history sqlx wrote byte for byte (same table, SHA-384 of each file), so a database migrated by the build before is a no-op.

- `migrations!` names each file. The unit test `the_migrations_listed_are_the_files_of_the_directory` fails when a file of `migrations/` is not in the list.
- An applied migration is never edited, here as in `orch-store-postgres`: add a numbered file and name it in `migrations!` (`src/store.rs`).
- Both migrators take sqlx's advisory lock of the database, so they serialise if started together (a test does).
