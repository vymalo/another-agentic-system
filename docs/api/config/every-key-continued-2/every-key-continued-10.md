# The orchestrator's configuration file: Every key (continued) (10 of 16)

[All parts](../every-key-continued-2.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `artifacts.upload` | large files by a presigned upload ([`uploads/v1`](../../uploads-v1.md), [ADR 0058](../../../architecture/09-architecture-decisions.md)). Absent: the extension is off and `raw` is the only way a file reaches a thread. Present: needs `artifacts.store: s3` **with** `artifacts.s3.publicEndpoint` (the directory store cannot presign), `threadTools.url` and `threadTools.secret` (the extension rides on `thread-tools/v1`, and its upload ids are signed with that key), and the `thread-tools` surface in `server.surfaces`; each is an error naming the key when missing. The extension is still activated only for an agent whose live card lists `uploads/v1` and `thread-tools/v1` and only while the store can presign | — | now (6a) |
| `artifacts.upload.maxBytes` | required with the section; 1 to 5368709120 (5 GiB, what one S3 `PUT` takes), and **not more than `artifacts.maxPerJobBytes`** (a file larger than a job may keep could never be kept; a deployment that wants a gigabyte raises `maxPerJobBytes`, which allows up to 4 GiB), so **the most in practice is 4 GiB**. Told to the agent in the message, checked when it asks for a slot and again when it names the upload | — | now (6a) |
