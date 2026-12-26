# Activity contents

The JSON Schemas of the activity contents are in [`vymalo-schemas-continued.json`](../../examples/schemas/vymalo-schemas-continued.json).

`a2ui-surface` is the ecosystem's type, not ours: `content` is `{a2ui_operations: [A2UI message]}` as sent by the agent, all the operations of one surface so far, and the snapshot says `replace: true` (ADR 0013, [A2UI](../a2ui/surfaces.md)).

## `vymalo.limit`

A limit held the run: deferred to the turn of its window, or stopped mid-run ([limits](../../limits.md)). Or the model is busy and the run waits in its queue: `waiting`, which holds and stops nothing. Or [a safety check](../../safety-stops.md) stopped it: `stopped` with the code `safety_stop`, `inUse` and `max` 0 and no `until`. The message id is `limit-<seq>`, and the activity does not `replace`.

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "type": "object",
  "required": ["action", "code", "limit", "inUse", "max", "message", "at"],
  "additionalProperties": false,
  "properties": {
    "action": { "enum": ["deferred", "stopped", "waiting"] },
    "code": { "enum": ["over_limit", "allowance_spent", "model_busy", "safety_stop"], "description": "The problem code a refusal of the same limit has; model_busy for waiting; safety_stop when a safety check stopped the run" },
    "limit": { "type": "string", "description": "The name of the limit, as over_limit names it (tokens_per_month, messages_per_hour); model_busy for waiting; the check (cpu_guard) for safety_stop" },
    "inUse": { "type": "integer", "minimum": 0, "description": "0 for waiting" },
    "max": { "type": "integer", "minimum": 0, "description": "0 for waiting" },
    "until": { "type": "string", "format": "date-time", "description": "deferred: when the run starts. stopped: when the window turns, so when the person may send again. waiting: when the wait the model asked for ends, the event's time plus retryAfterSecs; absent when the agent gave no wait" },
    "retryAfterSecs": { "type": "integer", "minimum": 0, "maximum": 86400, "description": "waiting only: the seconds the model asked the agent to wait" },
    "message": { "type": "string", "description": "The words for the person" },
    "at": { "type": "string", "format": "date-time" }
  }
}
```

## `vymalo.project-proposal`

The [line](../../shared-projects-v1/line.md) of a shared project suggests where the person's words belong. `content` is the contract's `ProjectProposal` and `at`. The message id is `project-proposal-<id>`, and the activity says `replace: true`: it comes again when the person decided.

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "type": "object",
  "required": ["id", "text", "places", "state", "at"],
  "additionalProperties": false,
  "properties": {
    "id": { "type": "string", "format": "uuid" },
    "text": { "type": "string", "description": "The words to send. The person may change them" },
    "places": {
      "type": "array", "minItems": 1, "maxItems": 4, "description": "Best first",
      "items": {
        "type": "object",
        "required": ["title", "readers", "why"],
        "additionalProperties": false,
        "properties": {
          "threadId": { "type": "string", "format": "uuid", "description": "Absent: a new chat" },
          "title": { "type": "string" },
          "readers": { "enum": ["everyone", "only_me"] },
          "agentId": { "type": "string", "description": "The project's agent the chat is with, or would start with" },
          "teamId": { "type": "string", "description": "The same for a team. Never beside `agentId`" },
          "why": { "type": "string", "maxLength": 200 }
        }
      }
    },
    "state": { "enum": ["open", "sent", "closed"] },
    "sentTo": { "type": "string", "format": "uuid", "description": "sent only: the chat the words went to" },
    "at": { "type": "string", "format": "date-time" }
  }
}
```
