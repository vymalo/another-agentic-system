# AG-UI binding: vymalo.* schemas (continued) (2 of 11)

[All parts](../vymalo-schemas-continued-2.md)

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "type": "object",
  "required": ["action", "code", "limit", "inUse", "max", "message", "at"],
  "additionalProperties": false,
  "properties": {
    "action": { "enum": ["deferred", "stopped"] },
    "code": { "enum": ["over_limit", "allowance_spent"], "description": "The problem code a refusal of the same limit has" },
    "limit": { "type": "string", "description": "The name of the limit, as over_limit names it (tokens_per_month, messages_per_hour)" },
    "inUse": { "type": "integer", "minimum": 0 },
    "max": { "type": "integer", "minimum": 0 },
    "until": { "type": "string", "format": "date-time", "description": "deferred: when the run starts. stopped: when the window turns, so when the person may send again" },
    "message": { "type": "string", "description": "The words for the person" },
    "at": { "type": "string", "format": "date-time" }
  }
}
```
