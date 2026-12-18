# Message parts: what the message shows

Part of [Message parts (v1)](../message-parts-v1.md).

The person's `TEXT_MESSAGE_START` holds `metadata["vymalo.parts"]`, the parts in order:

```json
[
  { "kind": "data", "mediaType": "application/vnd.pages+json", "data": { "pages": [1, 2] } },
  { "kind": "file", "fileId": "file-…", "size": 1234, "mediaType": "image/png", "filename": "shot.png" }
]
```

A file part says its id and the size, type and name the orchestrator kept; `filename` is absent when none was given. The member is absent when there is no part. The event log keeps the same references, never bytes.

A **reader of a shared thread** sees the words and none of the parts. A fork copies the files its messages name, with the thread.
