# Child sessions: 4. A person starts a session

Part of [child sessions (v1)](../child-sessions-v1.md).

A message to the parent context, no `taskId`, activated, with a `start` under the URI:

```json
{"message": {
  "role": "user", "messageId": "msg-…-031", "contextId": "ctx-parent",
  "parts": [{"text": "List every place that writes the session header."}],
  "metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {
    "start": {"agent": "planner", "description": "Find the writers", "keepOpen": true,
              "config": {"maxTurns": 20, "timeLimit": 10}}}},
  "extensions": ["https://agents.vymalo.com/a2a/extensions/child-sessions/v1"]
}}
```

- `agent` is one of the card's. `description` is required: 1 to 80 characters, one line, not blank, no control character. `keepOpen` defaults to `false`. [`config`](start-config.md) is optional. Unknown members are ignored. No `contextId` starts a new parent context.
- The text is round 1's prompt, not a parent turn.
- The answer is round 1's task in the new child context, which the client adopts ([ADR 0055](../../architecture/09-architecture-decisions.md)). A running parent task also reports `opened` with `by: "person"`.
- The parent agent learns the report of the session's latest round at its next step, marked as the person's. It says that the round happened and what it produced, never the person's message. An earlier round that another replaced meanwhile is not reported on its own.

Refusals: [refusals](refusals.md). The round runs under the access tier the message names ([access tier](../access-tier-v1.md)), capped by the helper's rules. A round the parent's model starts runs under the parent's.
