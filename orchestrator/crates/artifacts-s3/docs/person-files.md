# Person's files

`S3PersonFiles::new(config)` and `S3PersonFiles::of(artifacts)` implement `PersonFiles` ([ADR 0128](../../../../docs/architecture/09-architecture-decisions.md)) in the same bucket, with the same client, credentials and prefix.

- A file is the object `[<prefix>/]files/<hex(sha256(account id))>/<thread>/<sha256>`, kept with its media type, hash and file name, as an artifact is.
- A read refuses a file over the caller's `max` before it reads the body. It hashes what it read; bytes that miss the key are `Corrupt`.
- A copy is one `CopyObject`. `delete_thread` and `delete_account` list one prefix and delete what is there. `account_bytes` lists the account's prefix and sums the sizes.
- The binary builds it beside the artifact store (`ConfiguredFiles`) and the routes `/api/files/...` call it.

Tests: `person_files_conformance!` against the stub (and against `ORCH_TEST_S3_URL` when set), and the adapter's own cases.
