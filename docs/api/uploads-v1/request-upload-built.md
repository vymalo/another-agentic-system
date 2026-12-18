# Uploads: `request_upload` as built

Part of [3. The tool `request_upload`](request-upload.md).

- **The id carries its claims.** The artifact part holds neither hash nor size, so a bare MAC could not be checked without a table. The id is `<kid>.<base64url(JSON {t: thread, j: job, h: sha256, s: size, m: type, e: expiry seconds})>.<base64url(HMAC-SHA-256)>`. The MAC covers `"uploads/v1\n<kid>.<payload>"` under the thread-tools key `kid` names, so a rotation reads old ids and a thread-tools token is never an id (the domain line differs). At most 1024 bytes.
- **Four signed headers:** `x-amz-meta-sha256` and `x-amz-meta-filename` make an upload read back like a file the orchestrator put itself (ADR 0032).
- **`mediaType` is normalised** to lower-case `type/subtype`, parameters dropped, with one spelling per image type (`image/jpg` and `image/pjpeg` become `image/jpeg`, `image/svg` becomes `image/svg+xml`: the ingest's sniff table). That is the type signed, stored and served.
- **Checks run in this order** (cheap and local first; the card is a call to the agent): the caller is the addressed agent; uploads are offered and the store presigns; the task is not over; `size` within `maxBytes`; the job has room; the live card lists both extensions.
- **The live card is read** when the tool is listed and when it is called, never cached. `tools/list` offers `request_upload` to the addressed agent only, while the card lists both. The tool counts the job's files and bytes off the log (each content once); the dispatcher counts again at the reference.
