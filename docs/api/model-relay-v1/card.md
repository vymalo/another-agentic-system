# Model relay (v1): the card and activation

Part of [A2A extension: model relay (v1)](../model-relay-v1.md).

## 1. The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/model-relay/v1",
 "description": "Takes its model from the orchestrator's OpenAI-compatible endpoint for the thread.",
 "required": false}
```

Listed exactly (no other version, trailing slash or case), no `params`. The orchestrator reads the card on **every send** and fails closed.

## 2. Activation and the message

The URI goes in the `A2A-Extensions` header and `message.extensions` of a `SendStreamingMessage` **only when** all hold:

- the live card lists it;
- the request belongs to a thread and carries the thread grant, not the verifier's;
- a relay is configured (`modelRelay.enabled`, a model list, the thread-tools key);
- `modelRelay.agents` names the agent (default: every agent).
