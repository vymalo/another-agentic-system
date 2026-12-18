# Model relay: 1-2. The card and activation

Part of [model relay (v1)](../model-relay-v1.md).

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/model-relay/v1",
 "description": "Takes its model from the orchestrator's OpenAI-compatible endpoint for the thread.",
 "required": false}
```

Listed exactly, no `params`. The orchestrator reads the card on every send and fails closed. It names the URI in the `A2A-Extensions` header and `message.extensions` of a `SendStreamingMessage` only when all hold: the live card lists it. The request belongs to a thread and carries the thread grant (not the verifier's). A relay is configured (`modelRelay.enabled`, a model list, the thread-tools key); and `modelRelay.agents` names the agent (default: all).

[The message](message.md).
