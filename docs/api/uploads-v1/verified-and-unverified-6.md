# A2A extension: uploads (v1): Verified and unverified: 2026-10-14, the review of the build (RustFS run locally)

Part 6 of [A2A extension: uploads (v1): Verified and unverified](verified-and-unverified.md).

### 2026-10-14, the review of the build (RustFS run locally)

*Verified 2026-10-14 (by tests that ran, locally, against RustFS 1.0.1-preview.17, the pin of `compose.yaml`; CI runs the same in `orchestrator.yml`):* the S3 adapter's suites. With `ORCH_TEST_S3_URL` pass (93 tests). RustFS **enforces the signed checksum** on a presigned `PUT` (other bytes under it: `400 BadDigest`, nothing stored), **says `x-amz-checksum-sha256`. `Last-Modified`** on a `HEAD` signed with checksum mode, and refuses with `403` a request that differs from the slot in one thing. An `x-amz-*` header the signature does not cover is `AccessDenied: There were headers present in the request which were not signed`. The headers tried were `x-amz-acl`, an extra `x-amz-meta-*`, `x-amz-storage-class`, `x-amz-server-side-encryption`, `x-amz-tagging`, and `x-amz-copy-source` naming another thread's object, after which the key holds nothing of it. Another `content-type`, another key, another thread, and `GET`, `HEAD` or `DELETE` on the `PUT` URL are `SignatureDoesNotMatch`.

Next: [part 7](verified-and-unverified-7.md).
