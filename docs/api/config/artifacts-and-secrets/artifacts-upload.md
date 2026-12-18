# Every key: artifacts.upload

| Key | Type, default | Meaning |
|---|---|---|
| `artifacts.upload` | large files by presigned upload ([`uploads/v1`](../../uploads-v1.md)). Absent: off and `raw` is the only way a file reaches a thread | Needs `artifacts.store: s3` **with** `publicEndpoint`, `threadTools.url` and `secret` (upload ids are signed with that key), and the `thread-tools` surface (each an error naming the key). Activated only for an agent whose live card lists `uploads/v1` and `thread-tools/v1`, while the store can presign |
| `artifacts.upload.maxBytes` | required with the section; 1 to 5368709120 (5 GiB, one S3 `PUT`), **not more than `artifacts.maxPerJobBytes`** (so at most 4 GiB in practice; raise `maxPerJobBytes` for more) | Told to the agent, checked when it asks for a slot and again when it names the upload |
| `artifacts.upload.ttlSecs` | 30 to 3600, `300` | How long a slot's URL works; told to the agent |
