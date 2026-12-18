# Text stream: the card and activation

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/text-stream/v1",
 "description": "Streams its replies as they are written.",
 "required": false}
```

The orchestrator reads the card on **every send** and resubscribe (never cached) and fails closed: the URI must be listed exactly. There are no `params`.

It names the URI in the `A2A-Extensions` header and `message.extensions` of `SendStreamingMessage` and `SubscribeToTask` **only when the live card lists it**. Chunks are read as **data** whether or not the request activated the extension, as [steps](../steps-v1.md) are: a chunk that validates is a chunk.
