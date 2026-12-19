# `ScheduleStore`

Keeps a person's schedules. A supertrait of `ThreadStore`, so every implementer adds `impl ScheduleStore for X {}`; every method defaults to `Unsupported`. Testkit: `schedule_store_conformance!`. `MemoryStore` and `PgStore` implement it; SQLite does not.

| Group | Methods |
|---|---|
| Owner-scoped | `insert_schedule`, `get_schedule`, `list_schedules`, `delete_schedule` |
| Worker | `due_schedules`, `claim_schedule`, `bind_schedule_thread` |
| State | `stop_schedule`, `stop_by_credential`, `stop_all_of` (account erase), `record_refusal` |
| Firings | `end_firing`, `firings_in_flight` (the erase reads them), `begin_firing` (a firing with no claim; both return a `FiringId`, and `end_firing` takes it, so overlapping firings keep their own marks), `spend_unfired` (stops a late `at` as `missed`) |
| Agent-kept | `agent_schedules` (rows of `ScheduleSource::Agent`), `stopped_agent_schedules`, `mark_agent_copy_deleted` (feed the reaper) |

- `claim_schedule` is a compare and swap on `next_due`, so one worker fires. It wins only while the schedule is `active`, and marks the firing in flight (`FIRING_LEASE`, 45 s, no renewal).
- `Schedule` has a field `remote`; literals need it.
- `AgentClient::schedule_call` and `scheduled_firings` answer `AgentScheduleError::NotOffered` unless an adapter implements them. `ByTransport` forwards both.
- `ScriptedAgent` plays an agent that keeps schedules (`keep_schedules`, `set_firings`).
