# Schedules

`schedule` holds the pure rules of a person's schedules.

- `Timetable` is a five-field cron expression in UTC or an IANA zone, or one `at` instant. `next_due(after)`, `due` and `until` take the instant, so nothing reads a clock.
- A late firing fires once and arms the first due time after `now`: missed slots are not replayed.
- The cron parser is ours, with property tests; no dependency.
- `ScheduleSource` is closed (`orchestrator`, `agent`). `ScheduleRefusal` has a `code()` and the request field it is `at()`.
- `Origin::Schedule` marks a `user_message` a schedule sent.

## Agent-kept schedules

`ScheduleSource::Agent`, `Schedule::remote`, `KnownExtension::Schedules` (`SCHEDULES_EXTENSION`), two more `ScheduleRefusal` values, and `Input::ScheduleFired` (a closed enum: new in every `match` on `Input`). It appends the person's prompt and the agent's answer and starts no job.
