# Child sessions: the sessions object

Part of [3. Events](events.md).

Every `Task` of the parent context returned to an activated request carries the context's sessions under the URI in `Task.metadata`. That covers the answer to `SendMessage`, a stream's first event, `GetTask` and each task of `ListTasks {contextId}`. Open sessions first, then the 16 most recently closed.

```json
"metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {
  "sessions": [
    {"session": "01936f1c-…-04b", "contextId": "…", "agent": "planner",
     "description": "Plan the migration", "keepOpen": true, "state": "idle",
     "config": {"maxTurns": 20},
     "round": {"number": 2, "taskId": "…", "state": "TASK_STATE_COMPLETED"}}
  ]
}}
```

- `state` is `working`, `idle` or `closed`. A round waiting for the person is `working` with `round.state` `input-required`.
- A [deleted](closing.md) session is never listed. Read again, the object is the truth; events only say when to read.

**Each task of a child context** carries its own session: `{session, parentContextId, agent, description, keepOpen, round, by, state, closing}`. It adds `config` when set and `deleted: true` when deleted. `closing` says a close waits for the round to end. A round stream also carries it on the update that ends the round and on the one where `closing` turns true. So a client following one round needs no parent task.
