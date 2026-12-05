# Schedules: where each rule is held

For agents. The page for people is [schedules](../../../docs/api/schedules-v1.md).

| Rule | Where | Test |
|---|---|---|
| Cron parse, next due, zones, DST, `at`, late firing | `orchestrator/crates/core/src/schedule.rs` (pure: every function takes the instant) | `core/src/schedule/tests.rs` (unit and proptest, brute-force scan) |
| Where a schedule lives (the port) | `orchestrator/crates/ports/src/schedules.rs`; `ScheduleStore` is a supertrait of `ThreadStore`, default methods answer `Unsupported` (SQLite, the inbox test double) | `ports/src/testkit/schedules.rs`, run by `ports/tests/schedule_conformance.rs` and `store-postgres/tests/schedules.rs` |
| The table | `store-postgres/migrations/0047_schedules.sql`, `store-postgres/src/schedules.rs` | the Postgres suite cannot skip |
| Owner predicate | in each store query, never in a handler | `another_owner_never_reads_or_deletes_it` |
| Fire once | `claim_schedule`: `UPDATE ... WHERE next_due = $armed` | `concurrent_claims_have_one_winner`, `two_workers_firing_the_same_schedule_make_one_message` |
| Firing as a message | `App::fire_into_thread` (the one seam) then `post_scheduled` or `create_thread_as`, origin `Origin::Schedule` | `app/tests/schedules.rs` |
| The worker | `ScheduleWorker` in `app/src/schedules.rs`, started in `bin/orchestrator/src/boot.rs` | `tick()` is driven by the tests through `fire_due_schedules(now, ..)` |
| 422 mapping | `api/src/problem.rs` (`AppError::Schedule`) | `api/tests/schedules.rs` |

## Deviations from the first plan, and why

* **The definition is a table beside the log, not events.** A thread's log exists only once the thread does, and the thread is made at the first firing. The firings are in the log (`user_message`, origin `schedule`).
* **The due time is a column read by polling, not an inbox timer row.** An inbox timer names a thread, and a schedule has none until its first firing. Polling is safe because `claim_schedule` is a compare and swap (invariant 3: stateless, any replica).
* **Roles are kept with the schedule** because a firing has no token.

## The agent-side seam

`ScheduleSource` is a closed enum with one value, `Orchestrator`. The planned `schedules/v1` extension adds `Agent`: the compiler then points at every place that decides what to do with a schedule. A firing that arrives from an agent as a task calls `App::fire_into_thread`.
