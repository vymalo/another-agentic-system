# Tests

- **Unit:** a file name read as sqlx reads it (`-- no-transaction` included; bad names, `.up.sql`, `.down.sql` refused); table name and versions checked; the lock key against CRC-32's check value; the floor's default and the refusal's text.
- **`tests/sqlx_history.rs`**, against what sqlx 0.9 did, recorded before it left the workspace:
  - `every_migration_sqlx_read_reads_as_sqlx_read_it`: every migration of `tests/sqlx-0.9-history.txt` (the workspace's on 2026-11-21 with version, description, SHA-384 and transaction recorded by sqlx itself, never edited) reads to the same values; a later migration needs no line; no database.
  - `the_lock_key_is_the_one_sqlx_took`: the key sqlx took for four database names, read from `pg_locks`, is `lock_id`'s; no database.
  - `a_list_is_checked_against_its_directory`: a file left out of the list, and one the directory lacks.

Against a server: [Postgres tests](tests-postgres.md).
