# API at a glance

| Worker | Trait it needs | What the trait asks of the application |
|---|---|---|
| `ScheduleWorker`, `ScheduleConfig` | `ScheduleFirer` | `fire_due(now, limit)`, `import_firings(since, rows)` |
| `ThreadSweepWorker`, `ThreadSweepConfig` | `IdleSweep` | `retention_days()`, `erase_idle(owner, id)` (refusing with `IdleRefusal`), `erased(threads)`; the same pass erases a temporary chat after `TEMPORARY_THREAD_HOURS` |
| `UsageSweepWorker`, `UsageSweepConfig` | `UsageSweep` | `retention_months()`, `swept(tasks)` |
| `InboxSweepWorker`, `InboxSweepConfig` | `InboxSweep` | `inbox_retention_days()` (`None` for `forever`), `removed(class, n)`; the same pass removes answer reports 90 days old whatever the inbox age |
| `FileSweepWorker`, `FileSweepConfig` | `FileSweep` | `files_retention_days()` (`None` for `forever`), `removed(files)` |
| `OrphanSweepWorker`, `OrphanSweepConfig` | `OrphanSweep` | `orphan_files_retention_days()` (`None` for `forever`), `removed(objects)` |
| `PurgeWorker`, `PurgeConfig` | `FilePurge` | `purge_files(thread, owner)` |
