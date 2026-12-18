# Steps: the card and activation

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/steps/v1",
 "description": "Reports its tool calls and its sub-agents' work as nested steps.",
 "required": false}
```

The orchestrator reads the card on **every send** (never cached) and fails closed: the URI must be listed exactly. There are no `params`.

It names the URI in the `A2A-Extensions` header and `message.extensions` of `SendStreamingMessage` and `SubscribeToTask` (a resubscribe) **only when the live card lists it**.

The response is read as **data** whether or not the request activated the extension, as A2UI is ([ADR 0013](../../architecture/09-architecture-decisions.md)). A status that carries a valid step is a step, so a stream, a resubscribe and a poll map to the same events.
