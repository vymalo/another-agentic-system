# A2A extensions: files and uploads

Part of [the extension index](extensions.md#the-table).

| Extension | URI suffix | Status | What it is for | Contract |
|---|---|---|---|---|
| **Uploads** | `uploads/v1` | ⚠️ partial · the orchestrator's side is built against mocks (the tool, card, ingest, S3 presigned `PUT`, downloads by redirect); the chart's files host and the web are not. adam-rs lists it on every card; at the stack's pin it is served in part (the coder's `share_file` sends a file over `UPLOADS_INLINE_MAX_BYTES`, 10 MiB, by reference; a folder agent has no such tool). The default local stack cannot use `request_upload`: its directory store cannot presign. The upload stack (`dev/compose.upload.yaml`, RustFS) can, and `cargo xtask ci upload-e2e` runs the coder through it | A presigned `PUT` for one file too large for the message, straight to the bucket, then a reference. | [`uploads-v1.md`](uploads-v1.md), ADR 0058 |
| **File refs** | `file-refs/v1` | ⚠️ partial · the A2A adapter sends the parts, tested against the fake agent; no agent lists it; the run route sends parts behind `chat.parts` (on by default) | A person's files named by id, never by link or bytes, with data parts, on a message and a steer. | [`file-refs-v1.md`](file-refs-v1.md) |
