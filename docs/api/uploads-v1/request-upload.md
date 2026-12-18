# Uploads: 3. The tool `request_upload`

Part of [uploads (v1)](../uploads-v1.md).

On the [thread-tools](../thread-tools-v1.md) endpoint, authenticated by the thread's token. The caller must be `main`: the orchestrator keeps no file of an [asked agent](../thread-tools-v1/ask-agent.md).

**Input** (all required):

- `filename`: cleaned as for any file, 255 bytes.
- `mediaType`: declared, and sniffed again.
- `size`: 1 to `maxBytes`.
- `sha256`: 64 lower-case hex characters. The key is `threads/<thread>/<sha256>`.

**Result** (`structuredContent`, and the same JSON as text):

```json
{"uploadId": "<kid>.<payload>.<mac>",
 "url": "https://agentic-files.example/artifacts/threads/<thread>/<sha256>?X-Amz-...",
 "method": "PUT",
 "headers": {"content-type": "<mediaType>", "x-amz-checksum-sha256": "<digest, base64>",
             "x-amz-meta-sha256": "<digest, hex>", "x-amz-meta-filename": "<cleaned name, percent-encoded>"},
 "expiresAt": "2026-10-11T12:05:00Z"}
```

The agent must send `method`, `url`, every header in `headers` with these values, and the bytes. A request that differs in a signed part is refused by the bucket. `url`'s host is `artifacts.s3.publicEndpoint`. `expiresAt` is RFC 3339 (`artifacts.upload.ttlSecs` from now). `uploadId` is a MAC over thread, job, hash, size, type and expiry: the dispatcher checks it with no table.

[Errors](request-upload-errors.md) and [built behaviour](request-upload-built.md).
