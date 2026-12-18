# Uploads: 1-2. The card and activation

Part of [uploads (v1)](../uploads-v1.md).

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/uploads/v1",
 "description": "Uploads large files to the bucket by a presigned URL the thread tools give.",
 "required": false}
```

Listed exactly (no other version, trailing slash or case), no `params`. The card must also list [`thread-tools/v1`](../thread-tools-v1.md), which carries the tool; a card listing `uploads/v1` alone counts as listing neither.

The orchestrator names the URI in the `A2A-Extensions` header and `message.extensions` of a `SendStreamingMessage` only when all hold:

- the live card, read for this message, lists `uploads/v1` and `thread-tools/v1`.
- the request belongs to a thread and carries the thread-tools grant for the addressed agent (`caller: main`).
- the store can presign (`artifacts.store: s3` with `artifacts.s3.publicEndpoint`) and `artifacts.upload.maxBytes` is set.

The grant is minted for the addressed agent only, by the delegation and by a steer. An `ask_agent` agent gets the thread's grant without the offer, is never told the limits, and its card is not read.

The message metadata under the URI holds the limits:

```json
{"https://agents.vymalo.com/a2a/extensions/uploads/v1": {"maxBytes": 1073741824, "ttlSecs": 300}}
```

`maxBytes` is the most one file may be; `ttlSecs` is how long a slot's URL works, so upload at once. A message that does not activate the extension is today's message, and an agent MUST NOT call `request_upload` unless one did.
