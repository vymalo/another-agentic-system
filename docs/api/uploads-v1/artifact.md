# Uploads: 4. The artifact that names the upload

Part of [uploads (v1)](../uploads-v1.md).

An A2A artifact whose part has no `raw` and no `url`: `filename`, `mediaType` and `metadata` under the URI with the `uploadId`. The dispatcher reads it like the `File` update of [ADR 0032](../../architecture/09-architecture-decisions.md) (decision 6), but first checks the MAC, then the object:

1. `HEAD` the key: size and checksum as declared. Otherwise the turn says "the file could not be kept" (an `error` event, not retryable) and the object is [deleted](deletion.md).
2. A ranged `GET` of the first bytes for the sniffed type (an image must agree with its magic bytes), as for inline bytes.
3. Commit the artifact with `file:{sha256, size, filename}`. The log never holds the bytes.

A wrong or expired `uploadId` is the same error.

How it is built: [artifact checks](artifact-built.md).
