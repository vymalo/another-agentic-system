# Model relay: 1-2. The card and activation

Part of [model relay (v1)](../model-relay-v1.md).

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/model-relay/v1",
 "description": "Takes its model from the orchestrator's OpenAI-compatible endpoint for the thread.",
 "required": false}
```

Listed exactly, no `params`. The orchestrator reads the card on every send and fails closed. It names the URI in the `A2A-Extensions` header and `message.extensions` of a `SendStreamingMessage` only when all hold:

- The live card lists it.
- The message is for the agent the person talks to, or for one that agent asked. The verifier, a member of a team and a session an agent started get no relay.
- The configuration has a `modelRelay` section, and `modelRelay.agents` names the agent (default: all).
- The person's roles leave at least one model ([`auth.roles.<role>.models`](../config/roles/roles-keys.md)).

A message whose token cannot be made is not sent.

[The message](message.md).
