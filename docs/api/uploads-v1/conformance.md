# Uploads: conformance

Part of [uploads (v1)](../uploads-v1.md).

A build is tested for (the fake agent plays the agent; the adam-rs pull request tests the real one):

- a card without the URI or `thread-tools/v1`, or a store that cannot presign: no activation, today's message, `request_upload` answers `not_activated` or `unsupported`.
- `request_upload` refuses each case of the error table and writes nothing.
- a `PUT` with the signed headers succeeds on a real S3-compatible server; other bytes, another type or another key are refused.
- an artifact with a wrong or expired `uploadId` is not committed.
- an object not as declared, over a limit or late is not committed. It is deleted, unless the thread already keeps a file with that hash.
- the log, export and every frame hold no URL, signature or `uploadId` (the URL is a secret for minutes).
- `cargo xtask dev e2e artifact` passes unchanged for `raw`.

Tested in:

- `crates/e2e/tests/uploads.rs`: real dispatcher and A2A adapter, thread-tools endpoint, S3 adapter over an in-process stub, the fake agent's `upload` script.
- `crates/app/tests/uploads.rs`, `crates/surface-thread-tools/tests/uploads.rs` and `crates/thread-token/tests/upload.rs`.
- `crates/artifacts-s3`, also over a real server with `ORCH_TEST_S3_URL`.
- `cargo xtask ci upload-e2e`, with `dev/compose.upload.yaml` (a step of `Coder E2E`): the real coder shares an 11 MiB file. It asks for a slot, `PUT`s to RustFS and names the `uploadId`. The script then checks the object, the artifact, the secrecy and the download.

A WireMock agent can neither call the tool nor `PUT`, and the id is bound to the job, so the scenario uses the real coder.
