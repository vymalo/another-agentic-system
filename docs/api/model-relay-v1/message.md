# Model relay (v1): the message

Part of [A2A extension: model relay (v1)](../model-relay-v1.md). The card and activation are on [the card page](card.md).

## 2. The message

The metadata under the URI:

```json
{"url": "https://orchestrator.example/model-relay/1b4e28ba-2fa1-11d2-883f-0016d3cca427",
 "token": "<section 3>", "expiresAt": "2026-10-11T14:00:00Z",
 "models": [{"id": "fast", "label": "Fast", "contextWindow": 131072}, {"id": "deep"}],
 "model": "deep"}
```

| Member | Meaning |
|---|---|
| `url` | `modelRelay.publicUrl` plus `/model-relay/<threadId>`. An OpenAI client's base URL is `{url}/v1` |
| `token` | **A secret**: the agent's API key here, never in its model's context or logs |
| `expiresAt` | The token's `exp`, RFC 3339 |
| `models` | Models the token allows: `id`, optional `label`, `contextWindow`. At most 16. Never an upstream name, endpoint or key |
| `model` | Optional: the person's pick, an `id` in `models`. Absent: no pick |

**Every message gets its own token**; an agent uses the newest. The orchestrator never writes it to the log, outbox, a log line or a frame. An agent MUST NOT call the endpoint unless a message of its task activated the extension. It SHOULD NOT fall back to its own model when the relay refuses: a budget answer is the person's limit.
