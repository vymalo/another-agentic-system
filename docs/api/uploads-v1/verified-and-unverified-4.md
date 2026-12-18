# A2A extension: uploads (v1): Verified and unverified: 2026-10-14, the downloads' redirect (step 6b, RustFS run locally)

Part 4 of [A2A extension: uploads (v1): Verified and unverified](verified-and-unverified.md).

### 2026-10-14, the downloads' redirect (step 6b, RustFS run locally)

*Verified 2026-10-14 (by tests that ran, locally, against RustFS 1.0.1-preview.17; the same suites run over the stub with no server):* a presigned `GET` is served. With exactly the signed `response-content-disposition`, `response-content-type`. `response-cache-control` as the headers of the answer, for a disposition with spaces, quotes, `;`, `&`, `=`, `+`. `?`, `#`, `%`, `*`, `'` and UTF-8; a `Range` of it is a `206` with the overrides applied. A changed or removed member, one nobody signed (`response-content-encoding`, `-language`, `-expires`), another key or thread. The method `HEAD`, `PUT`, `DELETE` or `POST`, are `403 SignatureDoesNotMatch`; no signature at all is `403 AccessDenied`. A URL past its life is `403 AccessDenied: Request has expired`; RustFS adds no `X-Content-Type-Options`, `Content-Security-Policy` or `Access-Control-Allow-Origin`. Answers a preflight of a bucket with no CORS rule with `200` and no `Access-Control-*` header. The whole route (the owner's, over the stub and over RustFS, memory and Postgres) is `crates/e2e/tests/downloads.rs`.

Next: [part 5](verified-and-unverified-5.md).
