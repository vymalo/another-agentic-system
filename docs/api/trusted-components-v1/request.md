# Trusted components: the request

The request is an agent **`Message`** whose `metadata` holds the extension's URI:

```json
{"role": "agent", "messageId": "m-1", "taskId": "task-1",
 "parts": [{"text": "Use this to add your search server."}],
 "metadata": {"https://agents.vymalo.com/a2a/extensions/trusted-components/v1": {
   "component": "McpCredential",
   "hints": {"name": "My search", "scopes": ["search.read"], "expiresInDays": 30}}}}
```

- It may ride on a message with words or a surface, or stand alone.
- It may also be the `status.message` of an `input-required` status, with the same `metadata` and bounds. adam parks a turn only through that question.
- **One request per status message**, keyed by the message's id: the same status seen twice is one request. A task that returns to `input-required` with a new question asks again. On any other state a status message is not a carrier.
- `component` must be one this build draws, matched exactly. `hints` must be an object:

| Hint | Bound |
|---|---|
| `name` | 1 to 80 characters, no control character |
| `scopes` | at most 32 entries, each 1 to 128 bytes of visible ASCII with no space, quote or backslash (RFC 6749, as ADR 0046 checks) |
| `expiresInDays` | a whole number, 1 to 3650 |

Unknown members are ignored. A wrong type, a missing `component` or `hints`, an undrawn component or a hint out of bounds means **the request is not read at all**. There is no event and no card. It is never approximated.

The adapter drops a request for a component the card did not offer. An asked agent cannot make one.
