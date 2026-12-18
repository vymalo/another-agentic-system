# Mentions: what the agent receives

Part of [mentions (v1)](../mentions-v1.md).

When the addressed agent's live card lists the extension, the orchestrator names the URI in the `A2A-Extensions` header and in `message.extensions`. It puts this in the message `metadata` under the URI:

```json
{"https://agents.vymalo.com/a2a/extensions/mentions/v1": {
  "mentions": [
    {"agentId": "mock-researcher", "name": "Mock researcher", "label": "@researcher", "start": 64, "end": 75,
     "cardUrl": "http://mock-researcher:8080/.well-known/agent-card.json"}
  ],
  "coordinate": {"tool": "ask_agent"}
}}
```

| Member | Meaning |
|---|---|
| `mentions` | The references of this message, in order, plus `name` and `cardUrl` read from the registry at send time. A mention that cannot be resolved then goes with `agentId`, `label`, `start` and `end` only. |
| `coordinate` | `{"tool": "ask_agent"}`. Present only when the card also lists `thread-tools/v1`, a grant was minted, and the thread endpoint offers the tool. Absent: the agent has the references and no way to ask. |

The message text is not rewritten. The labels stay in it and `start`/`end` index it in UTF-16 code units. A fork's first task starts with the conversation it continues, and the offsets move past that preamble ([ADR 0029](../../architecture/09-architecture-decisions.md)). An agent that counts differently converts once, or finds the label.

The metadata also rides on a steered message ([`steer/v1`](../steer-v1.md)).

See [what the agent should do](what-the-agent-should-do.md).
