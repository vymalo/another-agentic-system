# Attachments: the request and the answer

Part of [Attachments (v1)](../attachments.md).

```
POST /rpc/procedure.uploadAttachment            Content-Type: application/cbor
{ threadId, data: <the bytes>, mediaType?, filename? }
```

| Argument | Rule |
|---|---|
| `threadId` | A thread of the caller's. Another person's thread, or an id that does not parse, is `not_found` ([ADR 0039](../../architecture/09-architecture-decisions.md)). |
| `data` | `Bytes`, exactly the file. **At most 10 MiB, a hard ceiling**; `artifacts.maxFileBytes` may lower it, never raise it. Send CBOR: JSON writes bytes as integers, about four times the size. |
| `mediaType` | Optional, one `type/subtype` (parameters dropped, lower-cased), else `bad_media_type`. The kept type is read from the bytes first: a declared image must match its magic bytes, else `application/octet-stream`; a generic declared type gives way to the bytes' type, then the name's extension. |
| `filename` | Optional (the `Content-Disposition` name), cleaned as every name is (last path segment, no control or direction characters, at most 255 bytes). One that cleans to nothing is `bad_filename`. Without it: `artifact-<8 hex digits>`. |

## The answer

```json
{"sha256": "1f0f…64 hex…", "size": 1234, "mediaType": "image/png",
 "filename": "dot.png", "url": "/api/threads/6a1c…/artifacts/1f0f…"}
```

`sha256` is the content's name in this thread. `url` names the file and is not served: read it with `readArtifact` by `threadId` and `sha256`. **The same bytes are stored once** per thread, so a retry after a lost answer is safe.
