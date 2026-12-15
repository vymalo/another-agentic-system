# Schedules in the application

This page is part of the [`orch-app` README](README.md).

**Schedules (issue #414).** `App::create_schedule`, `list_schedules`, `get_schedule` and `delete_schedule` serve the routes. `ScheduleWorker` (in [`orch-workers`](../workers/README.md), started by the binary, driving `App` through the `ScheduleFirer` trait) calls `App::fire_due_schedules`, which claims each due schedule and calls `App::fire_into_thread`. That is the one place a firing becomes a message, with origin `Origin::Schedule`. The first firing makes the thread. The refusals are `AppError::Schedule` (a 422 with a code) and `AppError::TooManySchedules`. `docs/api/schedules-v1.md` is the contract.

**Agent-kept schedules.** `NewSchedule` has a `source: Option<ScheduleSource>` field (breaking for callers that build it). With an agent whose live card lists `schedules/v1`, `create_schedule` makes the schedule at the agent and keeps a row (`ScheduleSource::Agent`). List, get and delete go through the agent. `ScheduleWorker` also calls `App::import_agent_firings` every `ScheduleConfig::agent_poll_interval` (of `orch-workers`). That call tells each finished firing to the schedule's thread with `Input::ScheduleFired`, which starts no job. `Inbound` has a new field `agent_firing` (use `..Inbound::default()`). See [schedules](../../../docs/api/schedules-v1.md).
