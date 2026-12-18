# Child sessions: 6. Closing a session

Part of [child sessions (v1)](../child-sessions-v1.md).

A message to the child context, activated, with a `close` under the URI (send one text part such as "close"):

```json
"metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {"close": {"cancel": false, "delete": false}}}
```

- An idle session closes at once by a task of its own that calls no model. A working one closes when its round ends; `"cancel": true` cancels the round first.
- **`delete: true`** deletes instead (adam-rs ADR 0054 decision 10) and implies `cancel: true`. The session is gone. It is never listed and its `maxOpen` place is freed. Later messages are refused as for a session that never existed, and requests about its context or rounds are `TaskNotFoundError`. It is never reopened.
- The answer is a task of the child context whose session says `closed`, or the working round with `closing: true`. A running parent task reports `closed`, with `deleted: true` when deleted.
- The parent's model cannot reuse it: its next `subagent_send` is an error result.
- `close` naming a `taskId`, or sent to a parent context, is `InvalidParams`. Send `delete` only to an agent known to honour it: an older one ignores it and closes.
- The orchestrator keeps a deleted session's child thread and log ([ADR 0039](../../architecture/09-architecture-decisions.md)): readable, taking no message.

`ListTasks {contextId}` of an unknown or another caller's child context is an empty page.
