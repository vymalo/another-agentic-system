# Activity contents

The JSON Schemas of the activity contents are in [`vymalo-schemas-continued.json`](../../examples/schemas/vymalo-schemas-continued.json).

`a2ui-surface` is the ecosystem's type, not ours: `content` is `{a2ui_operations: [A2UI message]}` as sent by the agent, all the operations of one surface so far, and the snapshot says `replace: true` (ADR 0013, [A2UI](../a2ui/surfaces.md)).

## `vymalo.limit`

A limit held the run: deferred to the turn of its window, or stopped mid-run ([limits](../../limits.md)). Or the model is busy and the run waits in its queue: `waiting`, which holds and stops nothing. The message id is `limit-<seq>`, and the activity does not `replace`.

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "type": "object",
  "required": ["action", "code", "limit", "inUse", "max", "message", "at"],
  "additionalProperties": false,
  "properties": {
    "action": { "enum": ["deferred", "stopped", "waiting"] },
    "code": { "enum": ["over_limit", "allowance_spent", "model_busy"], "description": "The problem code a refusal of the same limit has; model_busy for waiting" },
    "limit": { "type": "string", "description": "The name of the limit, as over_limit names it (tokens_per_month, messages_per_hour); model_busy for waiting" },
    "inUse": { "type": "integer", "minimum": 0, "description": "0 for waiting" },
    "max": { "type": "integer", "minimum": 0, "description": "0 for waiting" },
    "until": { "type": "string", "format": "date-time", "description": "deferred: when the run starts. stopped: when the window turns, so when the person may send again. waiting: when the wait the model asked for ends, the event's time plus retryAfterSecs; absent when the agent gave no wait" },
    "retryAfterSecs": { "type": "integer", "minimum": 0, "maximum": 86400, "description": "waiting only: the seconds the model asked the agent to wait" },
    "message": { "type": "string", "description": "The words for the person" },
    "at": { "type": "string", "format": "date-time" }
  }
}
```
