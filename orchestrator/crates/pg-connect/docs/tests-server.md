# Tests that need a server

- **`tests/tls.rs`** (`ORCH_TEST_TLS_DATABASE_URL`, `ORCH_TEST_TLS_ROOT_CERT`; CI does not set them, run by hand): `disable` is plain; `prefer` and `require` take an untrusted certificate; without `sslrootcert` neither verifying mode does; `verify-ca` accepts an address the certificate does not name and `verify-full` does not. On a plain server `prefer` falls back and `require` does not.
- **`tests/pool.rs`** (`ORCH_TEST_DATABASE_URL`): a pool on its own runtime is closed, its tasks awaited with `ended_within(LINGER)`, the runtime dropped: every connection ended with `Terminate`, as a forwarder records.
