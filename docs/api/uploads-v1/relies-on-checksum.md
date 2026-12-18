# Uploads: what the build relies on

Part of [verified](verified.md).

The ingest takes the content hash from the checksum a `HEAD` reports when the store reports one. It hashes the object itself only when the store reports none. So it relies on a server that reports `x-amz-checksum-sha256` having checked it. RustFS does; AWS S3 is expected to, unverified.

A server echoing the claimed checksum unchecked would make the ingest vouch for other bytes of the declared size. The testkit case `other_bytes_than_declared_are_refused_or_never_vouched_for` fails on such a server. That is a finding for the owner, not a flaky test.
