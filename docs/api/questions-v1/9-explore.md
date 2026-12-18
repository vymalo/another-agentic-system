# Questions: 9. Explore, a helper on an option

Part of [questions (v1)](../questions-v1.md).

An option of a `single` or `multiple` question may carry one helper:

```json
{ "id": "iso", "label": "Follow ISO 8601", "recommended": true,
  "explore": { "mode": "spike", "agent": "planner", "brief": "Show the change to week() that follows ISO 8601." } }
```

| Member | Rule |
|---|---|
| `mode` | `spike`, `implement` or `investigate`. The list is closed. |
| `agent` | A helper in the card's `child-sessions/v1` `agents`. |
| `brief` | Plain text, 1 to 2 KiB: what the helper does. The question and the option's label go with it. |

A set holds at most 3 explores, one per option. An explore whose `agent` the live card does not list, or a card without `child-sessions/v1`, is dropped and the option stays (fail closed, [ADR 0008](../../architecture/09-architecture-decisions.md)).

[How each mode runs](explore-modes.md).
