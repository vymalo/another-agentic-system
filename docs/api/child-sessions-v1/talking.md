# Child sessions: 5. Talking to a session

Part of [child sessions (v1)](../child-sessions-v1.md).

A message to the child context, activated, is the person's words to the helper, as trusted as a message to the parent.

| The session is | A message with no `taskId` | A message naming the open round's `taskId` |
|---|---|---|
| `idle` | Starts the next round; the answer is its task. `UnsupportedOperation` past the agent's most rounds or its working-rounds limit | Refused: that round is over |
| `working` | Delivered into the open round, read at its next step; the answer is that round's task | A steer under [`steer/v1`](../steer-v1.md) when the card lists it and the request activates it; refused otherwise |
| `working`, round `input-required` (the helper asked) | Answers the round, as plain A2A does | Answers the round |
| `closed`, or idle past the limit | Refused: a closed session is never reopened | Refused |

A message into a working round, a steer and a close are never refused by the working-rounds limit.

A round is an ordinary A2A task: it streams steps, text and usage like the parent, and `GetTask`, `SubscribeToTask` and `ListTasks {contextId}` read it. **`CancelTask` of a working round** stops it: a kept-open session goes idle, another closes.

[Editing a session's config](edit-config.md) and [closing](closing.md) are messages to the child context too.
