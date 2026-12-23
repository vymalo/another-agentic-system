# orch-workers

The orchestrator's background workers: the schedule worker, the thread, usage and inbox retention sweeps and the file purge sweep. They also run the report of cloud agents with no row. Each is a loop with its timing and tunables. They moved out of [`orch-app`](../app/README.md) with no change of behaviour; the old `orch_app::` paths are gone, so import from here.

Depends on [`orch-core`](../core/README.md) and [`orch-ports`](../ports/README.md) (clock, store, wakeup), and on nothing of `orch-app`. A worker is generic over one narrow trait that `orch-app` implements for `App<P>` by delegating to an existing method (`orch-app/src/workers.rs`). The binary builds them over `App<Stack>`. The firing and erasing logic stays in `App`; a worker only decides when to ask.

Each trait also gives its ports (`type Ports`, `ports()`). `run(shutdown)` loops until the token fires; `tick()` or `sweep()` is one pass, for tests.

- [API at a glance](docs/api.md)

**Tests:** none of its own. They drive each worker over a real `App` on the memory ports, in `orch-app`: `tests/thread_retention.rs`, `usage_ledger.rs`, `inbox_retention.rs`, `file_retention.rs`, `orphan_retention.rs` and `delete.rs`. The report of cloud agents is tested in `orch-app`, `tests/cloud_agent_audit.rs`. Schedule firing goes through `App::fire_due_schedules` in `schedules.rs`. The usage sweep also removes the counts an account erase kept once their time has come (ADR 0098). Run `cargo test -p orch-app`.
