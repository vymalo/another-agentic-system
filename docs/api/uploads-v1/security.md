# Uploads: 6. Security

Part of [uploads (v1)](../uploads-v1.md).

- A URL opens one key, one method, for minutes; the signature binds the checksum and type. The agent holds no store credential. Only the person's thread can name an upload: the MAC binds thread and job.
- The key is the content's hash, so a second `PUT` writes the same bytes. An object nobody names is an orphan, for the sweep of open question 46 (not built).
- **The size cap is checked after the fact.** The declared size binds at `request_upload` and again at the reference, but the bucket binds neither.
  - An agent can ask for a 1-byte slot for the hash of a 4 GiB blob and `PUT` the blob. The checksum matches and the bucket takes it.
  - The ingest then refuses the reference and deletes the object. Until then the bucket holds the bytes, and for good if the agent never names the `uploadId`.
  - Nothing bounds the slots a job may hold open.
  - **A bucket quota or the orphan sweep is required before uploads are enabled outside a development stack.**.
- **A deleted thread** ([ADR 0043](../../architecture/09-architecture-decisions.md)) does not close a still-valid URL. Deletion removes `threads/<deleted>/`, but a URL issued before works until `artifacts.upload.ttlSecs` and can write there again with nobody to name it. The sweep must cover keys of threads that no longer exist.
- Downloads are not part of this extension: the file routes stay the authorization point and [redirect](downloads.md). The [files host](files-host.md) limits what reaches the bucket.
