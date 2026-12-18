# A2A extension: child sessions (v1): 2. Activation: 4. A person starts a session

Part 7 of [A2A extension: child sessions (v1): 2. Activation](2-activation.md).

## 4. A person starts a session

A message to the **parent context**, with no `taskId`, activated, whose `metadata` holds under the URI a `start`:

```json
{"message": {
  "role": "user",
  "messageId": "msg-…-031",
  "contextId": "ctx-parent",
  "parts": [{"text": "List every place that writes the session header."}],
  "metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {
    "start": {"agent": "planner", "description": "Find the writers", "keepOpen": true,
              "config": {"maxTurns": 20, "maxOutputTokens": 4096, "timeLimit": 10}}
  }},
  "extensions": ["https://agents.vymalo.com/a2a/extensions/child-sessions/v1"]
}}
```

- `agent` is one of the card's `agents`. `description` is **required**: a string of 1 to 80 characters on one line, not blank, with no
  control character (it is trimmed). `keepOpen` defaults to `false`.

Next: [part 8](2-activation-8.md).
