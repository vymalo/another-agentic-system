# Tests

- **Unit:** a file name is read as sqlx reads it (`-- no-transaction` included). Bad names, `.up.sql` and `.down.sql` are refused. The table name and versions are checked. The lock key matches CRC-32's check value, and the floor's default and refusal text are pinned.
- **`tests/sqlx_history.rs`** compares with what sqlx 0.9 did, recorded before sqlx left the workspace. No database is needed.
  - `every_migration_sqlx_read_reads_as_sqlx_read_it`: every migration in `tests/sqlx-0.9-history.txt` reads to the same version, description, SHA-384 and transaction. The file holds the workspace's migrations of 2026-11-21 as sqlx recorded them, and is never edited. A later migration needs no line.
  - `the_lock_key_is_the_one_sqlx_took`: the key sqlx took for four database names, read from `pg_locks`, is `lock_id`'s.
  - `a_list_is_checked_against_its_directory`: a file left out of the list fails, and so does one the directory lacks.

Against a server: [Postgres tests](tests-postgres.md).
