# A2A extension: child sessions (v1): 6. Closing a session, part 4

Part 4 of [A2A extension: child sessions (v1): 6. Closing a session](6-closing-a-session.md).

| Situation | Error |
|---|---|
| A child context or round, not activated | `InvalidParams` |
| A `start` naming an unknown agent, a description over 80 characters (or missing), a malformed `start` or `close` | `InvalidParams` |
| A child context of another caller, or one that does not exist | `InvalidParams` for a message, `TaskNotFoundError` for a task |
| `maxOpen` sessions open | `UnsupportedOperationError` |
| A `start`, or a message to an idle session, while the agent's limit of rounds working in the parent context is reached (adam-rs: "4 rounds are already working in this context; wait for one to finish") | `UnsupportedOperationError` |
| A message to an idle session that has had the agent's most rounds (adam-rs: "session S has had 20 rounds, the most it may have") | `UnsupportedOperationError` |
| A `start` with no `description`, a blank one or one with a control character (adam-rs: "`start.description` is missing: it is a string") | `InvalidParams` |

Next: [part 5](6-closing-a-session-5.md).
