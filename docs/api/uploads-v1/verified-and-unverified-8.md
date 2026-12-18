# A2A extension: uploads (v1): Verified and unverified, part 8

Part 8 of [A2A extension: uploads (v1): Verified and unverified](verified-and-unverified.md).

*Unverified:* a `PUT` through the chart's Ingress with the signed `Host` (6b; run for the proxy in 6c, below, not for Traefik); that `object_store` 0.14.2's `Signer` and the `HEAD` the adapter signs itself are read the same by every S3-compatible server (AWS S3 itself was
not run); whether a signer of our own that signs `content-length` would make S3 and RustFS enforce the size.

### 2026-10-14, the build (step 6a)

*Verified 2026-10-14 (by tests that ran):* a presigned `PUT` signed with `content-type`, `x-amz-checksum-sha256`, `x-amz-meta-sha256` and `x-amz-meta-filename` is accepted by the S3 adapter's stub only with all four
and with the signed checksum; a `HEAD` signed in the query with `x-amz-checksum-mode: ENABLED` carries the stored checksum; the whole chain (card, grant, tool, `PUT`, reference, ingest, serve) runs in
`crates/e2e/tests/uploads.rs`.

Next: [2026-10-11, the design](verified-and-unverified-9.md).
