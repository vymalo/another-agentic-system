# A2A extension: child sessions (v1): 6. Closing a session, part 6

Part 6 of [A2A extension: child sessions (v1): 6. Closing a session](6-closing-a-session.md).

| Situation | Error |
|---|---|
| A request about a deleted session's context or one of its rounds, or a message to it | `TaskNotFoundError`: the context is known and gone, which is not an unknown context (`InvalidParams` for a message) |
| A message naming a round that is over | `UnsupportedOperationError`, as for a terminal task |

The `message` of a refusal is written for the person (it says the limit and what to do) and a client may show it as text; it is
the agent's, untrusted.

## 8. What the orchestrator does

[ADR 0072](../../architecture/09-architecture-decisions.md) in full; in short:

Next: [part 7](6-closing-a-session-7.md).
