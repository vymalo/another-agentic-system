# A2A extension: child sessions (v1): 2. Activation, part 6

Part 6 of [A2A extension: child sessions (v1): 2. Activation](2-activation.md).

```json
"metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {
  "sessions": [
    {"session": "01936f1c-…-04b", "contextId": "…", "agent": "planner", "description": "Plan the migration",
     "keepOpen": true, "state": "idle", "config": {"maxTurns": 20, "timeLimit": 10},
     "round": {"number": 2, "taskId": "…", "state": "TASK_STATE_COMPLETED"}}
  ]
}}
```

`state` is `working`, `idle` or `closed` (a round waiting for the person is `working`, its `round.state` `input-required`).
`config` is there when the session was started with one, and absent when none was asked for. A **deleted** session is never in
this object ([section 6](6-closing-a-session.md#6-closing-a-session)); the object says nothing of it at all. This
object, read again, is the truth; the events only say when to read it. A session also says its own state on each of its rounds
([section 5](2-activation-12.md#5-talking-to-a-session)), so a client that follows a round needs no parent task to learn that it ended or that the
session closed.

Next: [4. A person starts a session](2-activation-7.md).
