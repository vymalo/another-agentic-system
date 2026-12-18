# Schedules

[Index](../reference.md).

A person's schedules: a prompt sent to an agent at chosen times.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listSchedules` | query | Lists the person's schedules. | `agent?`: `String` | `ScheduleList` |
| `createSchedule` | mutation | Makes a schedule: a prompt sent to an agent at chosen times. | `body`: `CreateScheduleRequest` | `Schedule` |
| `getSchedule` | query | Reads one schedule. | `scheduleId`: `String` | `Schedule` |
| `deleteSchedule` | mutation | Deletes one schedule. | `scheduleId`: `String` | `NoContent` (`{}`) |
