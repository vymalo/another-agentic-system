# A2A extension: uploads (v1): Verified and unverified

This page is part of [A2A extension: uploads (v1)](../uploads-v1.md).

## Verified and unverified

### 2026-10-14, the files host (step 6c, a proxy in front of a local RustFS)

*Verified 2026-10-14 (by `deploy/chart/tests/files-host-proof.sh`, 139 checks: the Caddyfile the chart renders, in the chart's pinned Caddy image, in front of RustFS 1.0.1-preview.17, with `curl` sending the public `Host` and Traefik's forwarding headers and URLs signed for the public name by a script
of the same algorithm as `object_store`'s, checked against three of `object_store` 0.14.2's own test vectors (AWS's documented example, a signed `content-type` header, signed query members); not the orchestrator's presigner, not Traefik, not a browser):* a presigned `PUT` signed for the public Host, with the four headers of the slot, is stored through the proxy, and a presigned `GET` returns the bytes with the signed `response-*` overrides;
the `Host` reaches RustFS as it came, port included, and RustFS refuses another one; `nosniff`, the sandbox policy and `no-referrer` are on every answer, once, with no `Server` and no `Via` (the proxy's own 413 and 502 included, since the review; not the 400 and the `OPTIONS *` that Go's server answers before Caddy); a preflight of a listed origin is answered by the proxy and carries no `PUT`, another origin gets no CORS header; a path outside the key prefix (a listing with a valid signature, another bucket,
`//`, `/../`, the admin paths) is a 404; an unsigned query, an S3 subresource (RustFS ignores `?uploads=` and `?tagging=` on a signed `GET` and serves the object), a header-signed request, `DELETE`, `POST` and `PATCH` (even with a valid presigned `DELETE` URL) are refused; a `PUT` is a 405 with uploads off, and a body over `artifacts.upload.maxBytes` is a 413 (with a length and chunked),
stored nowhere; a path with a `%` (`%2F`, `%61`, `%2e%2e`) is a 404; a member of the query repeated is refused by RustFS; and the proxy's logs hold no signature, access-key id, query string or `Referer`, errors included.
*Verified 2026-10-14 (by `deploy/chart/tests/files-host-ci.sh`, 447 checks in CI: the same Caddyfile in front of a stub upstream that logs what reaches it):* an `OPTIONS` never reaches the upstream in any shape; a `PUT` that declares a length over `artifacts.upload.maxBytes` is a 413 and nothing reaches the upstream, with or without `Expect: 100-continue`; a chunked one is cut and **at most `maxBytes` reached it**; a `GET` or `HEAD` body is cut at one byte; the security headers are on the 413 and the 502 too. *Unverified:* Traefik in front (its timeouts and access log), the `NetworkPolicy` under netcup's CNI, the orchestrator's own presigner through the proxy, a browser, and the desktop app (`tauri://localhost`) through the redirect of `downloads: redirect`, whose origin a cross-origin redirect can taint to `null` (per Fetch, read not run), which the proxy never answers.

### 2026-10-14, the downloads' redirect (step 6b, RustFS run locally)

*Verified 2026-10-14 (by tests that ran, locally, against RustFS 1.0.1-preview.17; the same suites run over the stub with no server):* a presigned `GET` is served with exactly the signed `response-content-disposition`,
`response-content-type` and `response-cache-control` as the headers of the answer, for a disposition with spaces, quotes, `;`, `&`, `=`, `+`, `?`, `#`, `%`, `*`, `'` and UTF-8; a `Range` of it is a `206` with the
overrides applied; a changed or removed member, one nobody signed (`response-content-encoding`, `-language`, `-expires`), another key or thread, the method `HEAD`, `PUT`, `DELETE` or `POST`, are `403 SignatureDoesNotMatch`;
no signature at all is `403 AccessDenied`; a URL past its life is `403 AccessDenied: Request has expired`; RustFS adds no `X-Content-Type-Options`, `Content-Security-Policy` or `Access-Control-Allow-Origin`, and
answers a preflight of a bucket with no CORS rule with `200` and no `Access-Control-*` header. The whole route (the owner's, over the stub and over RustFS, memory and Postgres) is
`crates/e2e/tests/downloads.rs`. *Unverified:* AWS S3 itself, a real browser following the redirect with `DPoP` (A3), the Ingress and a RustFS CORS rule (6c).

### 2026-10-14, the review of the build (RustFS run locally)

*Verified 2026-10-14 (by tests that ran, locally, against RustFS 1.0.1-preview.17, the pin of `compose.yaml`; CI runs the same in `orchestrator.yml`):* the S3 adapter's suites with `ORCH_TEST_S3_URL` pass (93 tests).
RustFS **enforces the signed checksum** on a presigned `PUT` (other bytes under it: `400 BadDigest`, nothing stored), **says `x-amz-checksum-sha256` and `Last-Modified`** on a `HEAD` signed with checksum mode, and refuses with
`403` a request that differs from the slot in one thing: an `x-amz-*` header the signature does not cover (`x-amz-acl`, an extra `x-amz-meta-*`, `x-amz-storage-class`, `x-amz-server-side-encryption`, `x-amz-tagging`,
and `x-amz-copy-source` naming another thread's object, after which the key holds nothing of it) is `AccessDenied: There were headers present in the request which were not signed`; another `content-type`, another key, another
thread, and `GET`, `HEAD` or `DELETE` on the `PUT` URL are `SignatureDoesNotMatch`. *Verified 2026-10-14 by reading `object_store` 0.14.2 `src/util.rs`:* `content-length` is among the headers its signer rejects
(`RESERVED_SIGNED_HEADERS`), which is why the size is checked after the fact.

**What the build relies on, precisely.** The ingest takes the content hash from the checksum a `HEAD` reports when the store reports one, and reads and hashes the object itself only when it reports none. So the build
**does** rely on a server that reports `x-amz-checksum-sha256` having checked it against the bytes it stored (RustFS does, *verified* above; AWS S3 is expected to, *unverified*: it was not run). A server that echoed the claimed checksum without checking it would make the ingest vouch for
other bytes of the declared size; the ingest's own hash would be the only proof for such a server, and the ingest does not take it when a checksum is reported. The testkit case
`other_bytes_than_declared_are_refused_or_never_vouched_for` (run against every store and, with `ORCH_TEST_S3_URL`, against the real server) fails on such a server for bytes of the declared length; that is a finding for the
owner, not a flaky test.

*Unverified:* a `PUT` through the chart's Ingress with the signed `Host` (6b; run for the proxy in 6c, below, not for Traefik); that `object_store` 0.14.2's `Signer` and the `HEAD` the adapter signs itself are read the same by every S3-compatible server (AWS S3 itself was
not run); whether a signer of our own that signs `content-length` would make S3 and RustFS enforce the size.

### 2026-10-14, the build (step 6a)

*Verified 2026-10-14 (by tests that ran):* a presigned `PUT` signed with `content-type`, `x-amz-checksum-sha256`, `x-amz-meta-sha256` and `x-amz-meta-filename` is accepted by the S3 adapter's stub only with all four
and with the signed checksum; a `HEAD` signed in the query with `x-amz-checksum-mode: ENABLED` carries the stored checksum; the whole chain (card, grant, tool, `PUT`, reference, ingest, serve) runs in
`crates/e2e/tests/uploads.rs`.

### 2026-10-11, the design

*Verified 2026-10-11:* `object_store` 0.14.2 signs extra headers (`x-amz-checksum-sha256`, `content-type`) and query parameters into a presigned URL (`Signer::signed_url_opts`, read in
`src/signer.rs`); RustFS's S3 compatibility matrix lists "Presigned GET and PUT URLs" as Supported and checksums on copy as Supported
(<https://github.com/rustfs/rustfs/blob/main/docs/architecture/s3-compatibility-matrix.md>, no revision shown).

*Unverified* (that RustFS refuses a presigned `PUT` without the signed checksum header or with other bytes was *verified 2026-10-14*, above): ADR 0032's amendment says it checks a checksum header on an ordinary signed request; that a
`PUT` through the Ingress keeps the signed `Host`; the form S3 expects in `x-amz-checksum-sha256` (to be read from S3's documentation when the tool is written); and the adam-rs client side, which is
that repository's.
