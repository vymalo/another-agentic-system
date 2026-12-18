# API at a glance

| Item | What |
|---|---|
| `SqliteStore::open(path)` | the store and its lock. `Refused("already_open")` for a second process; `Internal` when the file or lock cannot open or a pragma is refused; `Corrupt` for a non-database |
| `migrate()` | applies `migrations/` in one `BEGIN IMMEDIATE` transaction, recording each in `schema_migrations` (`version`, `description`, `checksum`, `applied_at`). Idempotent; `Corrupt` when an applied file changed. Foreign keys are off during the run: a table rebuild would otherwise cascade `outbox` and `message_terms` away when it drops `events` |
| `path()` | the file's real path |
| `schema::MIGRATIONS_TABLE` | `schema_migrations`, not `sqlx`'s `_sqlx_migrations`: this file has no history to continue |
| `impl ThreadStore` | the port's contract ([`orch_ports::store`](../../ports/src/store.rs)): one transaction per write, fences inside, leases, forks, child sessions, purges, the inbox sweep, the file age sweep, and per-thread claim rules. The commit also writes the ledger and the index |
| `list_events_of_kind` | overridden. There is no `(thread_id, kind, seq)` index, so it walks the thread's rows and filters, in one round trip, decoding only kept rows |
| `impl UsageLedger` | `month`, `breakdown`, `thread_rows`, `backfill`, `sweep`, `pseudonymise_erased`, `sweep_kept` |
| `impl ThreadSearch` | `search_threads`, `backfill_search`, `search_backlog` |
| `impl PromptStore`, `TeamPresetStore`, `UserToolServerStore`, `AccountLinks`, `PendingAuthorizations` | the port's methods |
