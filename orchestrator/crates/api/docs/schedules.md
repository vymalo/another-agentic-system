# Schedules and imports

`src/schedules.rs` serves a person's schedules: four routes, every answer `private, no-store`, no prompt text logged ([`schedules-v1.md`](../../../../docs/api/schedules-v1.md)).

- `POST /api/schedules` takes an optional `source` (`orchestrator` or `agent`).
- The 422 codes `agent_schedules_not_offered` and `agent_refused` come from `ScheduleRefusal`.
- The record carries `state`, `stoppedReason`, `stoppedAt`, `lastRefusal`, `lastRefusalAt` and `pausedByBlock` (`App::schedules_paused_by_block`: the caller is blocked and the schedule is active).
- Test: `tests/schedule_stopping.rs`.

## Imports

`importThread` (`POST /api/thread-imports`, `imports::import_thread`) reads the file as the body, stops at `MAX_IMPORT_BYTES` (`413`, `too_large`) and calls `App::import_thread`. Test: `tests/thread_import.rs`.
