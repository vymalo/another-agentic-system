# Uploads: downloads (A1)

Part of [uploads (v1)](../uploads-v1.md).

Not an extension: no card, no activation. The same bucket, the other direction ([ADR 0058](../../architecture/09-architecture-decisions.md), A1).

![A file route redirects to a presigned GET](download.svg)

| | |
|---|---|
| **When** | `artifacts.s3.downloads: redirect` (off by default: the web's policy does not list the files host), the store can presign, and the file is not an inline SVG. Else the route streams as before |
| **First** | Every check the route had, unchanged: identity, owner or link, `artifact.read`, `Sec-Fetch-Dest`, the same 404 for every miss. A refusal is never a redirect. One `HEAD` gives type, size and name; the file is not read |
| **A failure** | A `HEAD` or signing failure is a 5xx (`503` with `Retry-After` for an unavailable store, else `500`), logged, never the bytes by another road (a fallback would hide a broken redirect). A file the store lost is the same 404 |
| **An SVG** | Shown inline (no `?download=1`), never redirected: sanitized (`orch-svg-clean`) and streamed up to 2 MiB. With `?download=1`, or over 2 MiB, redirected as an attachment |

The downloads are the procedures `readArtifact`, `readSharedArtifact` and `readPublicSharedArtifact` ([ADR 0133](../../architecture/09-architecture-decisions.md)). A `302` is no longer an HTTP answer to the caller: it is one `redirect` item with `location` and `cacheControl`. A `500` or `503` is the only item of a stream refused before it opens. The page follows the redirect with `fetch`, so the bucket must allow its origin (CORS). The web shows bytes from an object URL (`lib/file-access.ts`).

[The answer and the URL](download-answer.md).
