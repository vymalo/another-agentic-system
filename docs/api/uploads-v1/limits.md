# Uploads: 5. Limits and configuration

Part of [uploads (v1)](../uploads-v1.md).

| Key | Default | Meaning |
|---|---|---|
| `artifacts.upload.maxBytes` | none: the extension is off | Most one file may be: 1 byte to 5 GiB (one S3 `PUT`; no multipart), and not above `artifacts.maxPerJobBytes`, whose ceiling is 4 GiB. The effective ceiling is 4 GiB |
| `artifacts.upload.ttlSecs` | `300` | Life of a slot's URL, 30 to 3600 |
| `artifacts.maxPerJobBytes`, the file count | `100 MiB`, 50 | Uploaded files count. A deployment wanting a gigabyte raises the first (up to 4 GiB) |
| `artifacts.s3.publicEndpoint` | none | Host of every presigned URL: `https`, or `http` when `server.environment` is not `production`. Without it nothing is presigned |

`artifacts.upload` is refused (exit 78, naming the key) unless all of these hold:

- the store is `s3` with a `publicEndpoint`.
- `threadTools.url` and `threadTools.secret` are set.
- the thread-tools surface is mounted.

The keys are in [`config.md`](../config.md) and the schema.
