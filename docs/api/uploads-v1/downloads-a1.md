# A2A extension: uploads (v1): Downloads (A1)

This page is part of [A2A extension: uploads (v1)](../uploads-v1.md).

## Downloads (A1)

Not an extension: no card, no activation. The same bucket and the same public host, in the other direction, for the person who reads. [ADR 0058](../../architecture/09-architecture-decisions.md)'s amendment of
2026-10-11 (A1) decides it and its amendment of 2026-10-14 (step 6b) says what is built.

```mermaid
sequenceDiagram
  accTitle: Interaction: downloads (A1)
  accDescr: A sequence diagram, between Browser (or a reader of a link), File route (orch-api, deliver), App (readable*, redirectttl), ArtifactStore (S3, public signer), Bucket, at the public files host.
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

| | |
|---|---|
| **When** | `artifacts.s3.downloads: redirect` (off by default: the web fetches a file with `fetch` and its policy does not list the files host), the store can presign (`artifacts.s3.publicEndpoint`), and the file is not an SVG shown inline. Else the route streams, exactly as before. |
| **First** | Every check the route had, in the same order and unchanged: the identity, the owner or the link, `artifact.read`, the `Sec-Fetch-Dest` refusal and the same 404 for every miss. A refusal is never a redirect. |
| **The answer** | `302`, `Location`: the presigned `GET`, `Cache-Control: private, no-store` (`no-store` on the two link routes, whose hardening sets it on everything) and `Referrer-Policy: no-referrer` (it governs the request the browser is sent on, *verified 2026-10-14* in the Fetch and Referrer Policy specifications and *unverified* in a browser; the page that asked may be a share link's `/s/<token>`). No body, and none of the headers of a file: those are the bucket's answer. |
| **The URL** | Lives `artifacts.s3.presignTtlSecs` (300; 30 to 3600), and **at most 60 seconds** on the two link routes (a revoked link stops within a minute; a URL already issued cannot be recalled). It signs only `host` and three query members: |
| `response-content-disposition` | `inline` for a preview type without `?download=1`, else `attachment`, with the route's cleaned name (a printable-ASCII `filename` and the RFC 5987 `filename*`); a file with no usable name is `artifact-<8 hex digits>`. |
| `response-content-type` | The kept type for a preview type (`text/plain` and `application/json` with `; charset=utf-8` when shown), `application/octet-stream` for every other, as the streamed route sends it. |
| `response-cache-control` | `private, max-age=<the URL's life>`. The immutable year of the streamed route is lost for a redirected file. |
| **An SVG** | Without `?download=1` it is **never redirected** while it is shown inline: read, sanitized (`orch-svg-clean`) and streamed, up to 2 MiB, as ever. With `?download=1`, or when it is larger than 2 MiB (a file that big is not shown inline anyway: the streamed route sends it as an attachment), it is redirected as an attachment (the original bytes), by the size the `HEAD` said, and nobody reads it. |
| **The file is not read** | One `HEAD` says the type, size and name; the orchestrator signs, and the bucket sends the bytes. |
| **A failure** | A `HEAD` that cannot be answered or a signing that fails is a 5xx problem (`503` with `Retry-After` for a store that is unavailable, `500` for a fault of the deployment), logged, and **never the bytes by another road**: a fallback to the stream would hide a broken redirect. A file the store no longer holds is the same 404. |
| **What the bucket does not add** | `X-Content-Type-Options: nosniff`, `Content-Security-Policy: default-src 'none'; sandbox` and the CORS headers are not on a presigned answer (*verified 2026-10-14* for RustFS): the chart's files-host proxy adds `nosniff`, the policy and `no-referrer` (step 6c) to every answer it gives, its own 413 and 502 included (not to the 400 and the `OPTIONS *` that Go's HTTP server answers before Caddy sees the request), and the CORS headers for the origins of `rustfs.ingress.corsOrigins` alone. |

The three downloads are the procedures `readArtifact`, `readSharedArtifact` and `readPublicSharedArtifact` ([ADR 0133](../../architecture/09-architecture-decisions.md)); `GET /api/threads/{threadId}/artifacts/{sha256}` and the two shared paths above name the handlers behind them. A `302` is not an HTTP answer to the caller any more: it is one `redirect` item of the stream (`location`: the presigned URL, `cacheControl`), and `500` and `503` are the error items (the first and only item of a stream refused before it opens). The page reads a redirect with `fetch` from the presigned URL, so the bucket must allow the page's origin (CORS), as it never had to for a navigation. The web reads these through its generated client (`lib/file-access.ts`) and shows the bytes from an object URL: no link can carry a file.

## Conformance

What a build is tested for (the orchestrator's fake agent plays the agent side; the adam-rs pull request tests the real one):

- a card without the URI, without `thread-tools/v1`, or a store that cannot presign: no activation, the message is what it is today, `request_upload` answers `not_activated` or `unsupported`;
- `request_upload` refuses each case of the error table and writes nothing;
- a `PUT` with the signed headers succeeds on a real S3-compatible server, and one with other bytes, another type or another key is refused;
- an artifact with a wrong or expired `uploadId` is not committed; an object that is not as declared, over a limit or late is not committed and is deleted, unless the thread already keeps a file with that hash;
- the log, the export and every frame hold no URL, no signature and no `uploadId` (the URL is a secret for minutes: it is not written anywhere);
- `dev/artifact-e2e.sh` passes unchanged for `raw`.

*As built,* these are tested in `crates/e2e/tests/uploads.rs` (the real dispatcher and A2A adapter, the thread-tools endpoint, the S3 adapter over an in-process S3 stub, both stores, the fake agent's `upload`
script), `crates/app/tests/uploads.rs` and `crates/surface-thread-tools/tests/uploads.rs` (every row of the error table, the ingest), `crates/artifacts-s3` (the presigned `PUT`, `HEAD` and the checksum over the stub and,
with `ORCH_TEST_S3_URL`, over a real server) and `crates/thread-token/tests/upload.rs`. There is no `dev/upload-e2e.sh`: a WireMock agent can neither call the tool nor `PUT`, and the id it must name is bound to the job it
was issued in, so no static reply can carry it.

## What is left

Not built, in the order of how much they matter before uploads are enabled outside a development stack:

- **A bucket quota or the orphan sweep (open question 46).** Until one exists, bytes the bucket takes stay until the ingest runs, and for good when the agent never names the `uploadId`: see *Security*. The sweep must cover keys of threads that no longer exist (ADR 0043) as
  well as keys of live threads that nothing refers to. **Required before uploads leave dev.**
- **A bound on the slots outstanding.** `request_upload` counts what the job has *kept*; a job can ask for any number of slots, each good for `artifacts.upload.ttlSecs`.
- **Built in 6c (2026-10-14), off by default:** the chart's public files host and its `NetworkPolicy` (`rustfs.ingress`), and the values `orchestrator.artifacts.{s3.publicEndpoint, s3.downloads, s3.presignTtlSecs, maxPerJobBytes, upload}`. The proxy's access log has no query string.
  **Built in 6d (2026-10-14):** `orchestrator artifacts migrate --from fs --to s3` and the chart's Job for it (`orchestrator.artifacts.migrate`, off by default), which copy the files of the directory store into the bucket under the same keys ([ADR 0058](../../architecture/09-architecture-decisions.md) A5.4); nothing of it touches this contract.
  **Not done:** the rollout itself (A5: the AWS properties, DNS, home-os's values, the sync that runs the Job and the deletion of the claim, which is the owner's), the web's upload surface and its policy for the files host (A3, stopped by the owner), and adam-rs's client side. Downloads by redirect (A1) are built
  on the orchestrator's side (6b) and **off by default**: `artifacts.s3.downloads: redirect` must not be set for a deployment that serves the stock web until A3 is done (a control plane that starts with it logs one warning that says so).
- **Owner actions in the cluster that the chart cannot take** (*unverified* for netcup): **Traefik's own access log** is the cluster's configuration, and its request line carries the query string (the signature) unless the field is dropped (Traefik v3's reference lists `accesslog.fields.queryParameters.defaultMode`, default `keep`);
  **Traefik's entrypoint `readTimeout`** (v3's default is 60 s) bounds how long a request body may take to arrive, so a large `PUT` on a slow link is cut there. And **consider a
  read-only credential for the signer** (the 6b review): today the key that signs the public `GET`s is the read/write one that `put`, `delete` and the presigned `PUT`s need; a signer for downloads only is a second key, and the chart does not provision RustFS's IAM.
- **No counters for downloads.** A redirect counts nowhere (how many `302`s, how many `HEAD`s or signings failed, how many files were streamed instead); the only trace of a failure is the problem log.
- **A second slot for the same hash overwrites the object's metadata** (its `content-type` and file name): the bytes are the same, the key is the same, and the later `PUT` wins. A fix is to short-circuit when `head(key)`
  finds an object already, or a signed `if-none-match: *` once that is verified on RustFS.
- **A transient store error in the ingest becomes a permanent refusal.** A `head`, `read_prefix` or `hash_object` that fails answers "the file could not be kept", and the idempotency key of the update keeps that answer on
  a redelivery, so the agent cannot try again. The refusal should be retried when the error is transient.
- **The upload id is signed with the thread-tools key itself**, with a domain line, not with a subkey derived from it (HKDF): a compromise of the one key is a compromise of both, and the domain line is the only
  separation.
- **`hash_object` is bounded only by the request timeout (60 s)**, not by the size: a store that gives no checksum makes the ingest read the object, and a large one may not be read in time.
- **A refused upload can delete a file another delegation of the thread is keeping at that moment.** Between the `put` of an inline file and the commit of its reference, the log does not hold it yet; a refusal of
  a slot for the same hash in another delegation of the same thread sees no file using the key and deletes it. It needs the same bytes sent inline and through a lying slot at once. The same delegation is covered.
- **Nothing signs `content-length`.** A signer of our own might make the bucket enforce the size (*unverified* on S3 and RustFS); `object_store` 0.14.2 cannot.
