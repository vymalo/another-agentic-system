# orch-schedules

The logic of a person's schedules: the request types (`NewSchedule`, `TimetableInput`), the checks on a timetable, and making, listing, reading and deleting a schedule, with the schedules an agent keeps (`source: "agent"`, A2A extension `schedules/v1`). It moved out of [`orch-app`](../app/README.md) with no change of behaviour; `orch-app` re-exports `NewSchedule` and `TimetableInput`.

Depends on [`orch-core`](../core/README.md) and [`orch-ports`](../ports/README.md), nothing of `orch-app`. `ScheduleService` (`create`, `list`, `get`, `delete`) runs the logic over a `ScheduleHost`, which `orch-app` implements for `App<P>` in `src/schedules.rs`. `ScheduleRefusal` stays in `orch-core`, next to the timetable rules. `ScheduleError` has seven variants and a `Classify` impl; `orch-app` maps it to `AppError` keeping the class. No driver type is in the trait. The application checks the person's rights (`thread.write`, `agent.invoke`) and the prompt before `ScheduleService::create`.

See: [The host trait](docs/host.md).
