# A2A extension: uploads (v1): Downloads (A1), part 2

Part 2 of [A2A extension: uploads (v1): Downloads (A1)](downloads-a1.md).

```mermaid
sequenceDiagram
  accTitle: Interaction: downloads (A1)
  autonumber
  participant W as Browser (or a reader of a link)
  participant R as File route (orch-api, deliver)
  participant A as App (readable_*, redirect_ttl)
  participant S as ArtifactStore (S3, public signer)
  participant B as Bucket, at the public files host

  W->>R: GET /api/threads/T/artifacts/SHA (or /api/shared/..., /api/public/shared/...)
  R->>R: Sec-Fetch-Dest, the value of download
  R->>A: readable_artifact / readable_shared_artifact / readable_public_artifact
  A-->>R: a ReadableFile (404, 401 or 403 otherwise, never a redirect)
  R->>A: redirect_ttl: downloads is redirect, the store can presign (min(ttl, 60) for a link)
  R->>S: head(key): type, size, name (no bytes)
  R->>R: redirect_overrides: an SVG shown inline is not redirected
  R->>S: presign_get(key, overrides, ttl)
  R-->>W: 302, Location: the presigned GET, Cache-Control: private, no-store, Referrer-Policy: no-referrer
  W->>B: GET the URL (nothing else)
  B-->>W: the bytes, with the signed content-disposition, content-type and cache-control
```

Next: [part 3](downloads-a1-3.md).
