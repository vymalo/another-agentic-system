# What it keeps from sqlx 0.9

| | sqlx's migrator and this one |
|---|---|
| History | `version BIGINT PRIMARY KEY, description TEXT, installed_on TIMESTAMPTZ, success BOOLEAN, checksum BYTEA, execution_time BIGINT`, in the table the crate names; created if missing |
| A migration | the file `<version>_<description>.sql`: the integer before the first `_`, the rest without `.sql`, each `_` a space; its text is in the binary |
| Checksum | SHA-384 of its text |
| Transaction | one, holding the SQL and the history row; none for a file starting `-- no-transaction` |
| Lock | `pg_advisory_lock(0x3d32ad9e * crc32(current_database()))` (CRC-32/ISO-HDLC) for the whole run, on the run's connection; released at its end, an error included (sqlx keeps it on an error) |
| Refusals | before anything is applied: a row that did not succeed (`Dirty`); a version the history has and this build does not (`VersionMissing`). Where its version comes (a lower unapplied one is applied first): a checksum that differs (`VersionMismatch`) |
| Session | `TimeZone = UTC` and `DateStyle = ISO, MDY` for the run, as sqlx sets them per connection |

A reversible migration (`.up.sql`, `.down.sql`) is refused: sqlx runs only `up`, and none exists here.
