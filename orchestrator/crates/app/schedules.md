# Schedules in the application

Part of the [`orch-app` README](README.md). Contract: [`schedules-v1.md`](../../../docs/api/schedules-v1.md).

`App::create_schedule`, `list_schedules`, `get_schedule` and `delete_schedule` serve the routes. `ScheduleWorker` (in [`orch-workers`](../workers/README.md), started by the binary, driving `App` through `ScheduleFirer`) calls `App::fire_due_schedules`, which claims each due schedule and calls `App::fire_into_thread`. That is the one place a firing becomes a message, with origin `Origin::Schedule`, and the first firing makes the thread. Refusals are `AppError::Schedule` (422 with a code) and `AppError::TooManySchedules`.

## Agent-kept schedules

`NewSchedule.source: Option<ScheduleSource>` is new (breaking for callers that build it). With an agent whose live card lists `schedules/v1`, `create_schedule` makes the schedule at the agent and keeps a row (`ScheduleSource::Agent`). List, get and delete go through the agent.

`ScheduleWorker` also calls `App::import_agent_firings` every `ScheduleConfig::agent_poll_interval`. It tells each finished firing to the schedule's thread with `Input::ScheduleFired`, which starts no job. `Inbound.agent_firing` is new (use `..Inbound::default()`).

More: [credential](schedule-credential.md), [stopping](schedule-stopping.md).
