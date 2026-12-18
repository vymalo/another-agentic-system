# Schedules (v1): routes and refusals

Part of [A person's schedules (v1)](../schedules-v1.md).

| Route | Answer |
|---|---|
| `GET /api/schedules?agent=` | 200 `{limit, held, items}` ordered by `id`; `agent` keeps one agent's |
| `POST /api/schedules` | 201 with the schedule (200 as the procedure `createSchedule`). Body: `agent`, `prompt`, `timetable`, optional `source` |
| `GET /api/schedules/{id}` | 200 |
| `DELETE /api/schedules/{id}` | 204 |

A person holds at most 50 (`limit`); the 51st is **409 `too_many_schedules`**. The caller needs `thread.write` and `agent.invoke` over the agent. A bad JSON body or `source` is 400.

A broken rule is **422** with `code` and `at` (the request field), never a word of the prompt.

| `code` | `at` | When |
|---|---|---|
| `bad_cron` | `timetable.cron` | Not five valid fields, or over 200 characters |
| `never_fires` | `timetable.cron` | No day in the next eight years matches |
| `bad_zone` | `timetable.zone` | Not an IANA zone this build knows |
| `at_in_past` | `timetable.at` | Not after now |
| `empty_prompt`, `prompt_too_long` | `prompt` | Empty, or too long |
| `unknown_agent` | `agent` | Not usable by the caller, or unlisted |
| `agent_schedules_not_offered` | `source` | `agent` for a card without `schedules/v1`, or a delete at one that dropped it |
| `agent_refused` | `timetable` | The agent refused |
| `schedule_outlives_key` | `timetable` | Made with an API key, first time at or after the key's expiry |
| `agent_schedules_not_for_keys` | `source` | `agent` with an API key (a key's schedule is the orchestrator's) |
