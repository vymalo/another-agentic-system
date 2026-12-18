# Child sessions: 7. Refusals

Part of [child sessions (v1)](../child-sessions-v1.md).

An A2A error response; nothing is started or written. The `message` is the agent's, written for the person, untrusted.

| Situation | Error |
|---|---|
| A child context or round, not activated | `InvalidParams` |
| Unknown agent; `description` missing, blank, over 80 characters or with a control character; malformed `start` or `close` | `InvalidParams` |
| A child context of another caller, or none | `InvalidParams` for a message, `TaskNotFoundError` for a task |
| A bad [`start.config`](start-config.md) or `edit` | `InvalidParams` |
| `maxOpen` sessions open | `UnsupportedOperationError` |
| A start, or a message to an idle session, at the working-rounds limit (adam-rs: "4 rounds are already working in this context; wait for one to finish") | `UnsupportedOperationError` |
| A message to an idle session at the most rounds (adam-rs: "session S has had 20 rounds, the most it may have") | `UnsupportedOperationError` |
| A message to a closed session, one idle past the limit, or naming a round that is over | `UnsupportedOperationError` |
| A request about a deleted session | `TaskNotFoundError`: known and gone, not unknown |
