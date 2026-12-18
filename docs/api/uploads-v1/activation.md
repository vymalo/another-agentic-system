# Uploads: activation and the slot

The orchestrator names the URI in the `A2A-Extensions` header and `message.extensions` of a `SendStreamingMessage` **only when** all hold:

- the live card, read for this message, lists `uploads/v1` and `thread-tools/v1`;
- the request belongs to a thread and carries the thread-tools grant for the thread's addressed agent (`caller: main`);
- the store can presign (`artifacts.store: s3` with `artifacts.s3.publicEndpoint`) and `artifacts.upload.maxBytes` is set.

The grant is minted for the addressed agent only. An **asked** agent (`ask_agent`) gets it without the offer: it is never told the limits.

The message metadata under the URI holds the limits:

```json
{"https://agents.vymalo.com/a2a/extensions/uploads/v1": {"maxBytes": 1073741824, "ttlSecs": 300}}
```

`maxBytes` is the most one file may be. `ttlSecs` is how long a slot's URL works: upload at once.

A message that does not activate the extension is the message it is today. An agent MUST NOT call `request_upload` unless a message activated it.

## Lifecycle of a slot

`request_upload` is refused (too large, over the job's limits, no presigning store, an asked agent) or **issued**. An issued slot is **uploaded** by the agent's `PUT`, or **expires** with no `PUT` before `expiresAt`. An uploaded file is **referenced** when the artifact names the `uploadId` and the object is as declared, or **rejected** otherwise: an error event says the file could not be kept, and the object is deleted unless a file of the thread uses its key. One never named is left to the orphan sweep (not built).
