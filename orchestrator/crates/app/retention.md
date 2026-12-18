# orch-app: retention (ADR 0094)

`App::retention_removed(class, n)` adds to `retention_removed_total{class}` (R8). `App::retention_stats()` reads it as `RetentionStats`, one entry per `RetentionClass` in `RetentionClass::ALL` order. The sweeps call it through the worker traits (`IdleSweep::erased`, `InboxSweep::removed`, `FileSweep::removed`, `OrphanSweep::removed`); the binary calls it for the journal sweep.

`AppConfig::retention` (`RetentionSettings`) holds the ages of classes other than threads:

| Field | Meaning |
|---|---|
| `inbox_days`, `agent_journal_days`, `orphan_files_days`, `files_days` | `None` is `forever`; default 90 days |
| `files_in_bucket` | `retention.files: bucket` (R7): `FileSweep::files_retention_days` is `None` and the binary does not wire the age sweep |
| `sweep_interval` | between passes |

`App` implements `InboxSweep` (`inbox_days`), `FileSweep` (`files_days`) and `OrphanSweep` (`orphan_files_days`). The binary reads `agent_journal_days` and `sweep_interval` for `orch_agent_adam::JournalSweep`.

A file the store lacks, of a thread whose files the age sweep erased, is `AppError::FileErased` (`410`, `file_erased`).

Tests: `tests/inbox_retention.rs` (memory store, held clock), `thread_retention.rs`, `file_retention.rs`, `orphan_retention.rs`.
