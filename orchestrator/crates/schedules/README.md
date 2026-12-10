# orch-schedules

The logic of a person's schedules. It holds the request types (`NewSchedule`, `TimetableInput`) and the checks on a
timetable. It also holds making, listing, reading and deleting a schedule, with the schedules an agent keeps
(`source: "agent"`, A2A extension `schedules/v1`). It moved out of [`orch-app`](../app/README.md) with no change of
behaviour. `orch-app` re-exports `NewSchedule` and `TimetableInput`, so `orch_app::NewSchedule` still works.

## Where it sits

Depends on [`orch-core`](../core/README.md) and [`orch-ports`](../ports/README.md), and on nothing of `orch-app`.
`ScheduleService` runs the logic over a `ScheduleHost`. `orch-app` implements that trait for `App<P>` in
`src/schedules.rs`. The refusal type, `ScheduleRefusal`, stays in `orch-core`, next to the timetable rules.

## The host trait

`ScheduleHost` asks the application for seven things:

| Method | What it gives |
|---|---|
| `schedule_store()` | The `ScheduleStore` port |
| `agent_client()` | The `AgentClient` port, for `schedule_call` |
| `clock_now()` | The application's clock |
| `new_id_bytes()` | 16 unique bytes for a new schedule id |
| `endpoint_of(agent)` | Where the registry reaches an agent, if it lists one |
| `provisioned_per_person(agent)` | Whether the agent is provisioned per person |
| `offers_schedules(endpoint)` | Whether the live card lists `schedules/v1` |

No driver type is in the trait. The application checks the person's rights (`thread.write`, `agent.invoke`) and the
prompt before it calls `ScheduleService::create`. Every answer is a `ScheduleError`; `orch-app` maps it to
`AppError` and keeps the error class.

## What stays in `orch-app`

Firing a schedule puts a message in a thread, which needs the dispatcher. So `fire_due_schedules`,
`fire_into_thread` and the import of an agent's firings stay in `orch-app`. They use `firing_thread` and
`schedule_store_error` from this crate.

## API at a glance

`ScheduleService` has `create`, `list`, `get` and `delete`. `ScheduleError` has seven variants and a `Classify`
impl that matches each of them.

## Tests

Three unit tests cover the error classes and `firing_thread`. The tests of the flows run over a real `App` on the
memory ports, in `orch-app`: `tests/schedules.rs`. Run `cargo test -p orch-schedules -p orch-app`.
