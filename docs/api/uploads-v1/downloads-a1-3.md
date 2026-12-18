# A2A extension: uploads (v1): Downloads (A1), part 3

Part 3 of [A2A extension: uploads (v1): Downloads (A1)](downloads-a1.md).

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: downloads (A1)
  [*] --> Refused: a check fails (401, 403, the one 404): never a redirect
  [*] --> Readable: every check of the route passes
  Readable --> Streamed: downloads is stream, or the store cannot presign
  Readable --> Streamed: an SVG shown inline (read, sanitized, sent as ever)
  Readable --> Redirected: 302 to a presigned GET
  Readable --> Failed: the HEAD or the signing fails (404, 503 or 500; never the bytes by another road)
  Redirected --> Followed: the browser fetches the URL before it expires
  Redirected --> Expired: not fetched in time, the next request asks again
  Streamed --> [*]
  Followed --> [*]
  Expired --> [*]
  Refused --> [*]
  Failed --> [*]
```

Next: [part 4](downloads-a1-4.md).
