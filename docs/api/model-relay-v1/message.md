# Model relay: 2. The message

Part of [activation](card-activation.md).

The metadata under the URI:

```json
{"https://agents.vymalo.com/a2a/extensions/model-relay/v1": {
  "url": "https://orchestrator.example/model-relay/1b4e28ba-2fa1-11d2-883f-0016d3cca427",
  "token": "<the token>", "expiresAt": "2026-10-11T14:00:00Z",
  "models": [{"id": "fast", "label": "Fast", "contextWindow": 131072}, {"id": "deep", "label": "Deep"}],
  "model": "deep"
}}
```

| Member | Meaning |
|---|---|
| `url` | `modelRelay.publicUrl` plus `/model-relay/<threadId>`. An OpenAI client's base URL is `{url}/v1` |
| `token` | A secret: the agent's API key here, never in its model's context or logs |
| `expiresAt` | The token's `exp`, RFC 3339 |
| `models` | Models the token allows: `id` (the name to send), optional `label`, `contextWindow`. Never an upstream name, endpoint or key. At most 16 |
| `model` | Optional: the person's pick for this message, an `id` in `models`. Absent: no pick |

Every message gets its own token, and the agent uses the newest. The orchestrator never writes it to the log, outbox, a log line or a frame. An agent MUST NOT call the endpoint unless a message of its task activated the extension. It SHOULD NOT fall back silently to its own model when the relay refuses, because a budget answer is the person's limit.
