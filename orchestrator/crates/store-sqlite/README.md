# orch-store-sqlite

The SQLite implementation of the orchestrator's `ThreadStore` port and of the two supertraits it
builds — `UsageLedger` (ADR 0065) and `ThreadSearch` (ADR 0068): one file, one process, WAL, a
lock file, and every call on a blocking thread
([ADR 0076](../../../docs/architecture/09-architecture-decisions.md)
decisions 3 and 6; epic [#382](https://github.com/vymalo/another-agentic-system/issues/382) E2).

## Where it sits

An **adapter** of the ports in [`orch-ports`](../ports/README.md), checked by that crate's
conformance testkit ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)).
It is the store of a thread whose home is an application — a desktop, and later a phone — where the
orchestrator runs as a library and adam runs beside it in the same process. A deployment's thread
lives in Postgres ([`orch-store-postgres`](../store-postgres/README.md)) and never here: **a thread
has one home, fixed when it starts, and nothing else writes its log** (ADR 0076 decision 6). No
HTTP server, no Postgres and no `bin/orchestrator` depends on this crate; the library composition
root of ADR 0076 decision 4 will.

## What this milestone builds, and what it does not

| Port | State |
|---|---|
| `ThreadStore` — all 45 methods | **built**, and green on `thread_store_conformance!` (no skip); the thread's default model and reasoning effort ([ADR 0086](../../../docs/architecture/09-architecture-decisions.md)) is `threads.pick`, migration `0004_thread_pick.sql`; `admit_commit` counts and commits in one immediate transaction: the single writer is the lock |
| `UsageLedger` (ADR 0065) | **built** (milestone 2a, migration `0002`; `0011_usage_client_kind.sql` adds the kind of client a task's usage names, the SQLite form of Postgres `0046`, NULL in an embedding application, which has no edge in front of it), green on `usage_ledger_conformance!` with its `forget` hook (no skip) |
| `ThreadSearch` (ADR 0068) | **built** (milestone 2a, migration `0002`), green on `thread_search_conformance!` with its `forget` and `age` hooks (no skip) |
| `PromptStore` (ADR 0070) | **built** (milestone 2b, migration `0003`), green on `prompt_store_conformance!` (no skip; the suite needs no hook) |
| `TeamPresetStore` (ADR 0074) | **built** (migration `0007`), green on `team_preset_store_conformance!` in `tests/team_presets.rs` (no skip; the suite needs no hook, and the one writing transaction keeps the limit of fifty) |
| `UserToolServerStore` (ADR 0046) | **built** (migration `0005`), green on `user_tool_server_store_conformance!` (no skip; the suite needs no hook, and the races are kept by the one writing transaction) |
| `Wakeup` | **built** (`SqliteWakeup`, in-process broadcast channels: one file belongs to one process, so no `LISTEN`/`NOTIFY`), green on `wakeup_conformance!` (no skip) |
| `AccountLinks` (ADR 0064) | **built** (slice 3a of sys#279, migration `0020`), green on `account_links_conformance!` (`tests/account_links.rs`, no skip) |
| `PendingAuthorizations` (ADR 0046) | **built** (slice 4c, migration `0006`), green on `pending_authorizations_conformance!` with its `breaker` hook (no skip; the 32 takers of one state are serialised by the one connection) |

Each table below mirrors its Postgres twin. In every one, a SQLite transaction (`BEGIN IMMEDIATE`)
takes the place of the owner's advisory lock.

- **The prompt library** (`src/prompts.rs`, `migrations/0003_user_prompts.sql`) mirrors
  [`store-postgres/src/prompts.rs`](../store-postgres/src/prompts.rs). Each write is one transaction.
  One counter holds the revisions. The audience is a JSON array, matched with `json_each`.
- **The team presets** (`src/teams.rs`, `migrations/0007_user_team_presets.sql`) mirror
  [`store-postgres/src/teams.rs`](../store-postgres/src/teams.rs). One counter holds the revisions.
  Every statement carries the owner predicate. The one writer keeps the limit of fifty.
- **Push notifications** (`src/notifications.rs`, `migrations/0015_notifications.sql`) mirror
  [`store-postgres/src/notifications.rs`](../store-postgres/src/notifications.rs). The one writer keeps the limit of ten
  devices. Migration `0022_notification_device_digest` keeps a keyed digest of the address and no address: the application seals it in the secret store. Migration `0025_notification_presence` rebuilds `outbox` for the kind `notify` and adds `notification_presence`, the leases of presence.
- **People's own MCP servers** (`src/user_tool_servers.rs`, `migrations/0005_user_tool_servers.sql`)
  mirror [`store-postgres/src/user_tool_servers.rs`](../store-postgres/src/user_tool_servers.rs).
  The transaction makes the limit of eight atomic: nobody comes between the id, the count and the
  insert. The compare and swap of a revision is one transaction. `0008_user_tool_server_last4.sql`
  adds the `last4` column.
- **`outbox.refunded`** (`0009_outbox_refunded.sql`, ANR-1078) counts the claims that only waited.
  `wait_outbox` writes it: `retry_outbox` plus `refunded = refunded + 1`, fenced on `attempts`, which
  only goes up. `OutboxItem::counted_attempts()` reads it. An older build of the application ignores
  it. That is benign, because the embedded store is one process
  ([ADR 0076](../../../docs/architecture/09-architecture-decisions.md)).
- **Event kinds.** SQLite cannot alter a CHECK constraint, so a new kind rebuilds the table.
  `0010_thread_suggestions.sql` rebuilds `events` and `outbox` for the `thread_suggested` and
  `suggestions` kinds (ADR 0035 amended 2026-11-28), the SQLite form of Postgres `0039`.
  `0012_questions.sql` rebuilds `events` for the `questions_asked` and `questions_answered` kinds of
  `questions/v1` (ADR 0129), the SQLite form of Postgres `0049`.
  `0013_tool_approvals.sql` rebuilds `events` again for the `tool_approval_asked` and
  `tool_approval_answered` kinds of `approvals/v1` (ADR 0135), the SQLite form of Postgres `0050`.
  `0027_team_summary.sql` rebuilds `events` once more for the kind `team_summary`.
  `0016_team_log.sql` rebuilds `events` for the ten team kinds (ADR 0074) and adds `team_member_bindings`, the SQLite form of
  Postgres `0053`. `SqliteStore` implements `TeamBindingStore` on it (`src/team_bindings.rs`).
- **The pending authorizations** (`src/pending_authorizations.rs`,
  `migrations/0006_user_tool_oauth_pending.sql`) mirror
  [`store-postgres/src/pending_authorizations.rs`](../store-postgres/src/pending_authorizations.rs).
  `take` is one `DELETE … RETURNING` in a transaction, so a state goes to one taker under any race.
  `put` replaces the target's row and sweeps what has ended in another. Both keep the state's
  SHA-256, never its text. `0014_pending_link_target.sql` rebuilds the table. A target can now also be a person's
  link to an account (`link:github`, ADR 0064). It is the SQLite form of Postgres `0051`.
- **The account links** (`src/account_links.rs`, `migrations/0020_account_links.sql`) mirror
  [`store-postgres/src/account_links.rs`](../store-postgres/src/account_links.rs). The table holds no token. The id of an account is
  stored as the signed number with the same bits. The table refuses an empty owner, an unknown provider or state, and a login that is
  empty, over 100 characters or has a control character.

- **The API keys** (`src/api_keys.rs`, `migrations/0024_api_keys.sql`, and `0036_api_key_roles_mode.sql` for the roles mode) mirror [`store-postgres/src/api_keys.rs`](../store-postgres/src/api_keys.rs). The table holds a digest and the last four characters, never a key. Migration `0029_api_key_authentication.sql` adds `roles` and `last_used_at`. `tests/api_keys.rs` runs `api_keys_conformance!`.

- **The seen roles** (`src/person_roles.rs`, `migrations/0035_person_roles.sql`) mirror [`store-postgres/src/person_roles.rs`](../store-postgres/src/person_roles.rs): one row per person, the roles as a JSON array, and one upsert statement for `record`. `tests/person_roles.rs` runs `person_roles_conformance!`.

- **The seen roles** (`src/person_roles.rs`, `migrations/0035_person_roles.sql`) mirror [`store-postgres/src/person_roles.rs`](../store-postgres/src/person_roles.rs): one row per person, the roles as a JSON array, and one upsert statement for `record`. `tests/person_roles.rs` runs `person_roles_conformance!`.

`SqliteWakeup` is in-process broadcast channels (`src/wakeup.rs`).

## Conformance hooks

`SqliteStore::forget_usage_ledger`, `forget_search_index` and `age_search_index` make the store
behave as if the log predated the ledger or the index, or as if every thread had been indexed under
an older fold version. They are **test hooks, not production paths**: only the `forget` and `age`
arguments of the conformance macros call them. Without them the cases that play an older log are
skipped, and a skipped case is not a passing one.

## One file, one process

```rust
use orch_store_sqlite::SqliteStore;

let store = SqliteStore::open("/home/me/.local/share/orch/orch.sqlite")?;
store.migrate().await?;
```

`open` takes an exclusive advisory lock on `<path>.lock` (an exclusive `flock`, named after the
file's real path, so a symlink and its target share it) and refuses a second process with
`StoreError::Refused("already_open")`. The operating system releases the lock when the process
exits, including a `SIGKILL`, so a restart opens the file at once. A `:memory:` database is not
offered: it has no lock and no WAL, so it is a store with none of the guarantees this crate exists
for.

The file is opened in WAL, with `foreign_keys=ON`, a five-second busy timeout and
`synchronous=NORMAL` (WAL's durable-against-a-crash setting: an application crash loses nothing, a
power loss may lose the last transactions).

## API at a glance

| Item | What |
|---|---|
| `SqliteStore::open(path)` | the store and its lock; `Result<_, StoreError>`. `Refused("already_open")` for a second process, `Internal` when the file or its lock cannot be opened or SQLite refuses a pragma, `Corrupt` when the file is not a database |
| `SqliteStore::migrate()` | applies `migrations/` in one `BEGIN IMMEDIATE` transaction, recording each file in `schema_migrations` (`version`, `description`, `checksum`, `applied_at`); idempotent; `Corrupt` when an applied file changed afterwards. The foreign keys are off around the run (the store turns them on for normal work): a migration that rebuilds a table, because SQLite cannot alter a CHECK, would otherwise cascade the rows of `outbox` and `message_terms` away when it drops `events` |
| `SqliteStore::path()` | the file (its real path) |
| `SqliteStore::forget_usage_ledger()`, `forget_search_index()`, `age_search_index()` | the conformance hooks (see below): **test only**, never a production path |
| `impl ThreadStore for SqliteStore` | the methods of the port, with the contract of [`orch_ports::store`](../ports/src/store.rs): one transaction per write, the version check and the outbox and inbox fences inside it, the leases, the rail order, forks, child sessions, the purges, the inbox sweep (`delete_finished_inbox` and `delete_idle_watches`, ADR 0094; `0018_inbox_finished.sql` is the SQLite form of Postgres `0055`), the file age sweep (`idle_threads_with_files`, `mark_files_erased`, `finish_files_erased` and `files_erased`; `0019_thread_files_erased.sql` is the form of `0056`), and the per-thread rules of the two claims; the commit also writes the ledger and the index. `list_events_of_kind` is overridden (ANR-1717) and says what it costs: the table's primary key is `(thread_id, seq)` and there is **no `(thread_id, kind, seq)` index**, so the statement walks the thread's rows forward and filters the kind, in one round trip and decoding only the rows it keeps — the same scan as the port's provided default, without its pages |
| `impl UsageLedger for SqliteStore` | `month`, `breakdown`, `thread_rows`, `backfill`, `sweep` (ADR 0065), `pseudonymise_erased` and `sweep_kept` (ADR 0098, `0021_usage_kept.sql` adds `usage_tasks.keep_until`). `0017_usage_day_and_kind.sql` adds the UTC day and the kind of work of a row and backfills them from the log, the SQLite form of Postgres `0054` |
| `impl ThreadSearch for SqliteStore` | `search_threads`, `backfill_search`, `search_backlog` (ADR 0068) |
| `impl PromptStore for SqliteStore` | `insert_prompt`, `get_prompt`, `list_prompts`, `replace_prompt`, `delete_prompt` (ADR 0070) |
| `impl TeamPresetStore for SqliteStore` | `insert_team_preset`, `get_team_preset`, `list_team_presets`, `replace_team_preset`, `delete_team_preset` (ADR 0074), migration `0007` |
| `impl UserToolServerStore for SqliteStore` | `insert`, `get`, `list`, `replace`, `set_state`, `delete` (ADR 0046): the limit of eight and the compare and swap of a revision, each kept by one `BEGIN IMMEDIATE` transaction |
| `impl AccountLinks for SqliteStore` | `get`, `put`, `mark_needs_relink`, `remove` (ADR 0064): one row per person and provider, one person per account by `UNIQUE (provider, external_id)`; `put` is one `INSERT … ON CONFLICT (owner, provider) DO UPDATE` |
| `impl PendingAuthorizations for SqliteStore` | `put`, `take` (ADR 0046, slice 4c): the state as its SHA-256, taken once by one `DELETE … RETURNING`, the server's earlier state replaced by one `INSERT … ON CONFLICT` |
| `schema::MIGRATIONS_TABLE` | `schema_migrations`. Not `sqlx`'s `_sqlx_migrations`: a SQLite file of this store has no history to continue, and naming the table after `sqlx` would claim one |

## Concurrency

`rusqlite` is synchronous. Every call runs on a blocking thread
([`tokio::task::spawn_blocking`]) and takes the one connection behind a **`tokio::sync::Mutex`** (ADR 0115), so the
async runtime never waits on the file and the calls of one process serialise instead of racing for
the write lock. The lock is taken on the runtime *before* the blocking task starts (it is fair: calls go in the order they came), so a queued
call never occupies a blocking-thread-pool worker while it waits.

Each change is one `BEGIN IMMEDIATE` transaction: the version check, the outbox and inbox fences,
the events, the job, the binding, the watches, the timers, the fences' completions, the ledger's
rows and the index's keys are all in it, so a crash leaves none of them. `FOR UPDATE`, `FOR SHARE`
and `SKIP LOCKED` have no work to do in one writer and are not written; the guarantees they carried
hold because no second writer can be in the file.

Errors follow the port's rule (ADR 0009: no driver type in a signature): the driver's error is the
`source` of `StoreError`. `SQLITE_BUSY` and `SQLITE_LOCKED` are `Unavailable` (a lock that outlived
the timeout: retry), a row that does not read as the port's type or a file that is not a database is
`Corrupt`, and a statement SQLite rejects is `Internal`. A unique-constraint failure is read by the
statement that can hit one, because what it means depends on the index.

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- The ledger and the index
- The schema is not the Postgres one
- The bundled SQLite
- Tests
- Environment variables

## Cloud agents

Migration `0023_cloud_agents` adds the table `cloud_agents`, the SQLite form of Postgres `0060`, and `SqliteStore` implements `CloudAgentStore` over it (`src/cloud_agents.rs`, ADR 0131). The person's lock is a mutex of this process, because the lock file lets one process write the file. The tests are `tests/cloud_agents.rs`, on the testkit.

Migration `0026_person_blocks` adds the table `person_blocks`, and `SqliteStore` implements `PersonBlocks` over it (`src/blocks.rs`, issue #295), the SQLite form of the Postgres store. `tests/blocks.rs` runs `blocks_conformance!`.

Migration `0028_person_profiles` adds the table `person_profiles`, and `SqliteStore` implements `ProfileAssignments` over it (`src/profiles.rs`, issue #282). `tests/profiles.rs` runs `profiles_conformance!`.

Migration `0030_thread_import` adds the event kind `thread_imported` to the check on `events` (`thread-import/v1`), the SQLite form of Postgres `0068`.

Migration `0031_answer_reports` adds the table `answer_reports`, the SQLite form of the Postgres table, and `SqliteStore` implements the four answer-report methods of `ThreadStore` over it.

Migration `0034_run_limited` adds the event kind `run_limited` to the check on `events`. It is the SQLite form of Postgres `0072`. The kind records a run a limit deferred or stopped (`docs/api/limits.md`).
