# A2A extension: uploads (v1): Verified and unverified, part 7

Part 7 of [A2A extension: uploads (v1): Verified and unverified](verified-and-unverified.md).

*Verified 2026-10-14 by reading `object_store` 0.14.2 `src/util.rs`:* `content-length` is among the headers its signer rejects (`RESERVED_SIGNED_HEADERS`). Which is why the size is checked after the fact.

**What the build relies on, precisely.** The ingest takes the content hash from the checksum a `HEAD` reports. When the store reports one, and reads and hashes the object itself only when it reports none. So the build **does** rely. This holds on a server that reports `x-amz-checksum-sha256` having checked it against the bytes it stored. RustFS does, *verified* above. AWS S3 is expected to, *unverified*: it was not run. A server that echoed the claimed checksum without checking it would make the ingest vouch for other bytes of the declared size. The ingest's own hash would be the only proof for such a server, and the ingest does not take it when a checksum is reported. The testkit case `other_bytes_than_declared_are_refused_or_never_vouched_for` (run against every store and, with `ORCH_TEST_S3_URL`, against the real server) fails. On such a server for bytes of the declared length. That is a finding for the owner, not a flaky test.

Next: [part 8](verified-and-unverified-8.md).
