# Child sessions: 3. Events

Part of [child sessions (v1)](../child-sessions-v1.md).

While a parent task runs, each change of a session is a `TaskStatusUpdateEvent` of that task, with one event under the URI in `metadata`:

```json
"metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {
  "event": "opened", "session": "01936f1c-7a2e-7000-8000-00000000004b",
  "contextId": "ctx-k-01936f1c", "agent": "planner",
  "description": "Plan the migration", "keepOpen": true, "by": "agent",
  "config": {"maxTurns": 20, "timeLimit": 10},
  "round": {"number": 1, "taskId": "01936f1c-…", "state": "TASK_STATE_WORKING"}
}}
```

| `event` | When | Also carries |
|---|---|---|
| `opened` | A session started | `round` (1) |
| `round` | A later round started | `round` |
| `reported` | A round ended | `round`, `report`: `done`, `failed`, `canceled` or `blocked` (`input-required`) |
| `closed` | Closed by end of round, a close or the idle limit | `deleted: true` if [deleted](closing.md) |

Every event carries `session`, `contextId`, `agent`, `description`, `keepOpen`, `by` (`agent` or `person`) and `config` when set. `config` is the object its latest round runs with, clamped to the limits of that time.

`round.state` is the A2A state as the JSON spells it, `null` when unreadable; the orchestrator also reads the plain word. An event carries no report text: read it in the round's task. Events of one session come in order; sessions interleave.

Events are a latency optimisation: a missed one is recovered from the [sessions object](sessions-object.md).
