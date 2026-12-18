# orch-app: logic that moved out

| Crate | Holds | `App` side |
|---|---|---|
| [`orch-authz`](../authz/README.md) | roles, permissions, `Policy` (re-exported: `orch_app::Policy`, `Permission`, `Requester`) | |
| [`orch-workers`](../workers/README.md) | `ScheduleWorker`, `ThreadSweepWorker`, `UsageSweepWorker`, `PurgeWorker` | `src/workers.rs` implements their traits |
| [`orch-user-tools`](../user-tools/README.md) | add, edit, delete, authorize; `UserToolRefusal`, `ToolServerInfo` (re-exported) | `UserToolHost` in `src/user_tools.rs`: who holds `tools.user.add`, errors to `AppError` |
| [`orch-schedules`](../schedules/README.md) | request types, timetable checks, make/list/get/delete, agent-kept schedules; `NewSchedule`, `TimetableInput` (re-exported) | `ScheduleHost` in `src/schedules.rs`: rights, firing into a thread, errors |

## Configuration

No Cargo features or environment variables. The binary maps `DISPATCHER_CONCURRENCY` and `OUTBOX_LEASE_SECS` onto `DispatcherConfig`, and `INBOX_LEASE_SECS`, `INBOX_POLL_SECS`, `INBOX_PARKED_TTL_SECS`, `INBOX_MAX_ATTEMPTS` onto `InboxConfig` ([`orchestrator`](../../bin/orchestrator/README.md)). A send the dispatcher starts itself (an ask, a verification) carries the signed prompt of the thread's latest message (`App::thread_signed_prompt`; `tests/ask_dispatch.rs`, `tests/verifier.rs`).
