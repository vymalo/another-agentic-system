# Uploads: the tool `request_upload`

On the [thread-tools](../thread-tools-v1.md) endpoint, by the thread's token. The caller must be `main`: no file is kept for an asked agent.

**Input** (all required):

| Member | Meaning |
|---|---|
| `filename` | A name, cleaned as for any file (no separator, control or direction character; 255 bytes) |
| `mediaType` | The type the agent declares. The dispatcher sniffs it again, as for `raw` |
| `size` | Bytes, from 1 to `maxBytes` |
| `sha256` | The content's hash, 64 lower-case hex characters. It is the key: `threads/<thread>/<sha256>` |

**Result** (`structuredContent`, and the same JSON as text):

```json
{"uploadId": "<kid>.<payload>.<mac>", "url": "https://agentic-files.example/artifacts/threads/<thread>/<sha256>?X-Amz-...",
 "method": "PUT",
 "headers": {"content-type": "<mediaType>", "x-amz-checksum-sha256": "<digest, base64>",
             "x-amz-meta-sha256": "<digest, hex>", "x-amz-meta-filename": "<cleaned name, percent-encoded>"},
 "expiresAt": "2026-10-11T12:05:00Z"}
```

The agent sends `method`, `url`, **every** header as given, and the bytes. A request that differs in a signed part is refused. `expiresAt` is RFC 3339: the slot lives `artifacts.upload.ttlSecs`.

`uploadId` is a MAC, so the dispatcher checks it with no table ([as built](as-built.md)).

Checks run in this order, the card last: the caller is the addressed agent, the store presigns, the task is not over, `size` is within `maxBytes`, the job has room, the live card lists both extensions.
