# A2A extension: uploads (v1): Verified and unverified: 2026-10-11, the design

Part 9 of [A2A extension: uploads (v1): Verified and unverified](verified-and-unverified.md).

### 2026-10-11, the design

*Verified 2026-10-11:* `object_store` 0.14.2 signs extra headers (`x-amz-checksum-sha256`, `content-type`) and query parameters into a presigned URL (`Signer::signed_url_opts`, read in
`src/signer.rs`); RustFS's S3 compatibility matrix lists "Presigned GET and PUT URLs" as Supported and checksums on copy as Supported
(<https://github.com/rustfs/rustfs/blob/main/docs/architecture/s3-compatibility-matrix.md>, no revision shown).

*Unverified* (that RustFS refuses a presigned `PUT` without the signed checksum header or with other bytes was *verified 2026-10-14*, above): ADR 0032's amendment says it checks a checksum header on an ordinary signed request; that a
`PUT` through the Ingress keeps the signed `Host`; the form S3 expects in `x-amz-checksum-sha256` (to be read from S3's documentation when the tool is written); and the adam-rs client side, which is
that repository's.
