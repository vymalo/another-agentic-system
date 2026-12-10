# orch-secrets-pg

The default adapters of the orchestrator's sealed secrets, in its own Postgres
([ADR 0046](../../../docs/architecture/09-architecture-decisions.md),
the amendment of 2026-10-11 and "Amended 2026-10-14, slice 3"):
[`SecretStore`](../ports/README.md), the opaque material of a person's credentials, and
[`VaultStore`](../ports/README.md), a person's **named** secrets with versions ([ADR 0083](../../../docs/architecture/09-architecture-decisions.md),
the amendment of 2026-11-21). Both are **sealed** with AES-256-GCM; the database holds ciphertext and nothing it can read, and the
key is in the configuration, by reference.

## Where it sits

An **adapter** of the `SecretStore` and `VaultStore` ports in [`orch-ports`](../ports/README.md) ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)):
[`orch-credential-broker`](../credential-broker/README.md) keeps tokens, a pending flow's verifier and client secrets through it
and does not know where they go. Only the binary ([`orchestrator`](../../bin/orchestrator/README.md)) depends on this crate, behind the
Cargo feature `secrets-pg` (on by default). It uses it for the command `orchestrator secrets rewrap` and, **when `userToolServers.enabled`
and the file has a `secrets` section**, to build the service's `SecretStore` and the credential broker over it, in a pool of its own of four
connections (`PgSecretStore::connect`, so a lock that is held in the secret store can never keep a connection of the thread store, and the
other way round) and with `migrate()` at boot in every role; the routes of slice 4b reach it only through the broker, which holds the only handle (ADR 0046, slices 4a and 4b). It depends on `orch-ports` and `orch-core`, and on the two Postgres helpers of
[ADR 0076](../../../docs/architecture/09-architecture-decisions.md) (sys#382 E1): [`orch-pg-connect`](../pg-connect/README.md), which reads
the connection string and makes the TLS as sqlx did, and [`orch-pg-migrate`](../pg-migrate/README.md), which applies the migrations and continues
the history sqlx kept; on no other crate of the workspace. Its tests also apply `orch-store-postgres`' migrations (read from that crate's
`migrations/`), to show that the two sets of migrations live in one database.

**The vault (ADR 0083, ANR-642).** `PgVault` is the `VaultStore` of the same database and the same keyring, and this crate is the only
implementer; it is a port of its own because a named secret is not a tool server's credential (a write here **adds** a version and the
versions before it stay readable). Nothing of the binary wires it yet: the routes and the `SecretGenerate` and `SecretCollect`
components that use it are their own work (ANR-643 and ANR-644), and this crate builds the store they will compose. `PgSecretStore::vault()`
gives one over a store's pool and keys on the wall clock; `PgVault::new(store, clock)` takes the `Clock` the 24-hour grace runs on (a
test's). `migrate()` creates its table, so a deployment that runs the secret store runs the vault with no further boot step.

**Off sqlx (sys#382 E1, 2026-11-21).** The crate speaks to Postgres with `tokio-postgres` on a `deadpool-postgres` pool; `sqlx` is gone from it
and from its tests. The public items are the same but for the type `from_pool` takes (a `deadpool_postgres::Pool`), and so are the connection
string, the history table, the locks, the transactions and the errors' variants and classes; a few things a caller or the database can see did change
(no connection is closed for its age or idleness, `close()` does not wait, a client-side authentication error is a refusal):
[below](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/crates/secrets-pg/README.md#what-changed-with-the-driver) is the list.

## The table

`migrations/0001_user_secrets.sql`, one table, one sequence:

| Column | |
|---|---|
| `owner`, `server` | the key: the person (`UserId`, a lower-cased e-mail) and the text form of the `SecretServer` (`u-abcdefghij`, `link:github` for a person's link to an account (ADR 0064), and either with `#flow` after it for a pending flow). Primary key `(owner, server)` |
| `version` | the last version this key was given, from the sequence `user_secret_versions` |
| `v`, `kid`, `nonce`, `ciphertext` | **the envelope**: the format (1), the id of the key that sealed it, 96 random bits, the ciphertext followed by the 128-bit tag. Checks: `nonce` is 12 bytes, `ciphertext` at least 16 |
| `updated` | when the material last changed (`clock_timestamp()` at the write); `rewrap` does not touch it |

An index on `kid` serves `rewrap` and an operator's `SELECT kid, count(*) FROM user_secrets GROUP BY kid`, which shows how far a rotation is.

### Why its own history table

`sqlx` records applied migrations in `_sqlx_migrations`, and refuses to start when a version in that table is not among the migrations it was
built with (`VersionMissing`). If this crate and `orch-store-postgres` shared the table, each would see the other's versions as unknown, and both
would number their files from 1. So this crate's migrations are recorded in a table of their own: on sqlx through a `Migrator` renamed with `Migrator::dangerous_set_table_name`
(*verified 2026-10-14*, by reading `sqlx-core` 0.9.0, `src/migrate/migrator.rs`), and since sys#382 E1 through
[`orch-pg-migrate`](../pg-migrate/README.md)'s `Migrator::new(MIGRATIONS_TABLE, migrations!("migrations": "0001_user_secrets.sql"))`, which continues
the history sqlx wrote there byte for byte (the same table, the SHA-384 of each file), so a database migrated by the build before is a no-op. `migrations!`
names each file; the unit test `the_migrations_listed_are_the_files_of_the_directory` fails when a file of `migrations/` is not in the list. The crate needs nothing
of `orch-store-postgres`' schema, and the orchestrator's guard that **an applied migration is never edited** applies to `crates/secrets-pg/migrations` as to the
other directory: add a numbered file, and name it in `migrations!` (`src/store.rs`). Both migrators take sqlx's advisory lock of the database while they run, so
they serialize if started together (a test does).

## The vault's table

`migrations/0002_vault_secrets.sql`, one row per `(owner, name, version)`:

| Column | |
|---|---|
| `owner`, `name`, `version` | the key. `name` is the person's own (`VaultName`: 1 to 80 characters, no control character, no `#`); the table repeats the checks as a backstop. Primary key `(owner, name, version)` |
| `v`, `kid`, `nonce`, `ciphertext` | **the envelope**, as in `user_secrets` |
| `created` | the instant of the write, from the **store's clock** (not `clock_timestamp()`), so a test's clock is the one the grace runs on |
| `superseded` | when a later write of the name superseded this version; `NULL` while it is the current one. A partial unique index (`vault_secrets_current`) makes **one current version per name** true in the database, not only under the lock |

The associated data is the same encoding with a **`vault` domain in front**: `vault ‖ owner ‖ name ‖ version ‖ kid` (see
[the envelope](#the-envelope)), so a row moved to another owner, name or version does not open, and neither does one copied between
`vault_secrets` and `user_secrets`. A write takes `pg_advisory_xact_lock(vault_advisory_lock_key(owner, name))`, numbers the next version
with `max(high_water_version, max(version)) + 1` under it (`vault_names`, `migrations/0003_vault_names.sql`, one row per `(owner, name)` written in the same transaction, so a version is never reissued even if every row of the name is gone), marks the current row superseded and inserts the new one, in one `READ COMMITTED` transaction whose wait
for the lock is bounded (`LOCK_TIMEOUT`). `purge` is one `DELETE` of the superseded rows at or before `now - SUPERSEDED_GRACE`; a read
compares the same instant itself, so a version past its grace is refused even before the row goes.

## The envelope

AES-256-GCM (RustCrypto's [`aes-gcm`](https://crates.io/crates/aes-gcm) 0.11.1, licence `Apache-2.0 OR MIT`, `rust-version` 1.85: *verified 2026-10-14* from its manifest).
A **random 96-bit nonce** from the operating system (`getrandom`) for every seal, so two seals of one material differ. The **associated data**, authenticated and not stored:

```text
aad = v (1 byte) ‖ len(owner) ‖ owner ‖ len(server) ‖ server ‖ version ‖ len(kid) ‖ kid
```

Every `len` is eight bytes, big-endian, and so is the `version`. The length in front of each text makes the encoding unambiguous (owner `ab` with server
`c…` is never owner `a` with server `bc…`); `v` binds the format, and `kid` the key. A row copied to another owner, another server (or from a credential
to its pending flow), or given another version, or whose `kid` was edited (even to a key with the same bytes), **does not open**: `Corrupt`. The test
`the_associated_data_is_pinned_byte_for_byte` pins the encoding, and `a_seal_is_what_openssl_makes_of_the_same_key_nonce_and_associated_data` pins the
cipher: the vectors were made by OpenSSL 3.0.13 through Python `cryptography` 49.0.0 with an encoder of the associated data written separately
(*verified 2026-10-14*). Changing either makes every stored secret unreadable, so it would be a migration.

The key and the plaintext: `KeyBytes` and `SecretMaterial` are wiped when dropped; the buffers this crate seals and opens in are `Zeroizing` and made with room for the tag
(so they never move and leave a copy); the cipher's key schedule is wiped with the `zeroize` feature of `aes-gcm`. A copy the driver makes of a
bound parameter is the ciphertext.

**How many seals one key may make.** With random 96-bit nonces, NIST SP 800-38D, section 8.3, says "the total number of invocations of the authenticated
encryption function shall not exceed 2^32, including all IV lengths and all instances of the authenticated encryption function with the given key"
(*verified 2026-10-14*, <https://nvlpubs.nist.gov/nistpubs/Legacy/SP/nistspecialpublication800-38d.pdf>). Every `put`, `rotate` and `rewrap` of a row is a seal
under the current key: at 100 000 seals a day that is 118 years, at ten million a day 430 days. Rotate before a deployment gets near it.

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Versions, and the lock that numbers them
- Rotating the key, and `rewrap`
- What changed with the driver
- What the tests prove
- Dependencies, and what they cost
