# orch-workers

The orchestrator's background workers: the schedule worker, the thread, usage and inbox retention sweeps and the file
purge sweep. Each is a loop with its timing and tunables. They moved out of [`orch-app`](../app/README.md) with no
change of behaviour; the old `orch_app::` paths are gone, so import them from here.

## Where it sits

Depends on [`orch-core`](../core/README.md) and [`orch-ports`](../ports/README.md) (the clock, the store, the
wakeup), and on nothing of `orch-app`. A worker is generic over one narrow trait that `orch-app` implements for
`App<P>` by delegating to a method it already has (`orch-app/src/workers.rs`). The binary builds them over
`App<Stack>`. The firing and erasing logic stays in `App`; a worker only decides when to ask.

## API at a glance

| Worker | Trait it needs | What the trait asks of the application |
|---|---|---|
| `ScheduleWorker`, `ScheduleConfig` | `ScheduleFirer` | `fire_due(now, limit)`, `import_firings(since, rows)` |
| `ThreadSweepWorker`, `ThreadSweepConfig` | `IdleSweep` | `retention_days()`, `erase_idle(owner, id)`, refusing with `IdleRefusal`, `erased(threads)`; the same pass erases a temporary chat after `TEMPORARY_THREAD_HOURS` |
| `UsageSweepWorker`, `UsageSweepConfig` | `UsageSweep` | `retention_months()`, `swept(tasks)` |
| `InboxSweepWorker`, `InboxSweepConfig` | `InboxSweep` | `inbox_retention_days()`, `None` for `forever`, `removed(class, n)`; the same pass removes the answer reports that are 90 days old, whatever the inbox age |
| `FileSweepWorker`, `FileSweepConfig` | `FileSweep` | `files_retention_days()`, `None` for `forever`, `removed(files)` |
| `OrphanSweepWorker`, `OrphanSweepConfig` | `OrphanSweep` | `orphan_files_retention_days()`, `None` for `forever`, `removed(objects)` |
| `PurgeWorker`, `PurgeConfig` | `FilePurge` | `purge_files(thread)` |

Each trait also gives its ports (`type Ports`, `ports()`), where the worker reads the store, the clock and the
wakeup. `run(shutdown)` loops until the token fires; `tick()` or `sweep()` is one pass, for tests.

## Tests

None of its own. The tests drive each worker over a real `App` on the memory ports, in `orch-app`:
`tests/thread_retention.rs`, `usage_ledger.rs`, `inbox_retention.rs`, `file_retention.rs`, `orphan_retention.rs` and `delete.rs`. The usage sweep also removes the counts an account erase kept once their time has come (ADR 0098). The schedule firing is tested through
`App::fire_due_schedules` in `schedules.rs`. Run `cargo test -p orch-app`.
