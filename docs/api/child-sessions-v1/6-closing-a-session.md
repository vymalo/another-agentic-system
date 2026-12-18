# A2A extension: child sessions (v1): 6. Closing a session

This page is part of [A2A extension: child sessions (v1)](../child-sessions-v1.md).

## 6. Closing a session

A message to the child context, activated, whose `metadata` holds under the URI a `close` (its parts are not read; a client sends
one text part, such as "close"):

```json
"metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {"close": {"cancel": false, "delete": false}}}
```

Next: [part 2](6-closing-a-session-2.md).
