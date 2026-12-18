# A2A extension: child sessions (v1): 2. Activation: 5. Talking to a session

Part 12 of [A2A extension: child sessions (v1): 2. Activation](2-activation.md).

## 5. Talking to a session

A message to the **child context**, activated, is the person's words to the helper, as trusted as a message to the parent:

| The session is | A message with no `taskId` | A message naming the open round's `taskId` |
|---|---|---|
| `idle` | starts the next round; the answer is the new round's task. Refused (`UnsupportedOperation`) when the session has had the agent's most rounds, or when the agent's limit of working rounds in the parent context is reached | refused: that round is over |
| `working` | delivered into the open round, read at its next step (adam-rs ADR 0045 decision 1, as a message to a busy root context is); the answer is that round's task | a steer, under [`steer/v1`](../steer-v1.md): when the card lists it and the request activates it; refused otherwise |
| `working`, its round `input-required` (the helper asked) | answers the round, as plain A2A answers a task | answers the round |
| `closed`, or idle past the agent's limit | refused: a closed session is never reopened | refused |

A message delivered into a working round, a steer and a close are never refused by the limit of working rounds.

Next: [Editing a session's config](2-activation-13.md).
