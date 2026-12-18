# The vault (ADR 0083)

`PgVault` is the `VaultStore` of the same database and keyring, and this crate is its only implementer. It is a port of its own because a named secret is not a tool server's credential. A write adds a version, and earlier versions stay readable. The binary wires nothing yet. The routes and the `SecretGenerate` and `SecretCollect` components are other work. `PgSecretStore::vault()` gives one over a store's pool on the wall clock. `PgVault::new(store, clock)` takes the `Clock` the 24-hour grace runs on. `migrate()` creates its table.

`migrations/0002_vault_secrets.sql`, one row per `(owner, name, version)`:

| Column | |
|---|---|
| `owner`, `name`, `version` | the key. `name` is `VaultName`: 1 to 80 characters, no control character, no `#` (the table repeats the checks) |
| `v`, `kid`, `nonce`, `ciphertext` | the envelope, as in `user_secrets` |
| `created` | the write instant from the store's clock (not `clock_timestamp()`), so a test's clock is the one the grace runs on |
| `superseded` | when a later write superseded this version; `NULL` for the current one. The partial unique index `vault_secrets_current` makes one current version per name true in the database, not only under the lock |

Writes and purge: [vault writes](vault-writes.md).
