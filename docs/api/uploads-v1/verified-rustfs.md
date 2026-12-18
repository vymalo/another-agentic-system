# Uploads: verified against RustFS and the files host

Part of [verified](verified.md).

**Verified 2026-10-14 against RustFS 1.0.1-preview.17** (the pin of `compose.yaml`; CI runs the same; 93 S3 adapter tests):

- RustFS enforces the signed checksum on a presigned `PUT` (other bytes: `400 BadDigest`, nothing stored) and reports the checksum and `Last-Modified` on a checksum-mode `HEAD`, and refuses with `403` any request differing from the slot. An unsigned `x-amz-*` header (`x-amz-acl`, an extra `x-amz-meta-*`, `x-amz-copy-source` naming another thread's object, ...) is `AccessDenied`. Another type, key or thread, or `GET`, `HEAD`, `DELETE` on the `PUT` URL, is `SignatureDoesNotMatch`.
- `object_store` 0.14.2 rejects `content-length` among signed headers (`RESERVED_SIGNED_HEADERS`), which is why the size is checked after the fact.
- A presigned `GET` serves exactly the signed `response-*` overrides, including hard dispositions (spaces, quotes, `;`, `&`, UTF-8); a `Range` is `206`. A changed, removed or unsigned member, another key, or `HEAD`, `PUT`, `DELETE`, `POST` is `403`; an expired URL is `403`. RustFS adds no `nosniff`, CSP or CORS headers (`crates/e2e/tests/downloads.rs`).
- The files-host proxy: `deploy/chart/tests/files-host-proof.sh` (139 checks, the rendered Caddyfile in front of RustFS) and `files-host-ci.sh` (447 checks in CI, in front of a stub upstream). A signed `PUT` is stored through it. Unsigned queries, other methods, paths outside the key prefix and `%` paths are refused. An over-length `PUT` is 413. The logs hold no signature, query or `Referer`.
