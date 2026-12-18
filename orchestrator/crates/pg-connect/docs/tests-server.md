# Tests that need a server

- **`tests/tls.rs`** needs `ORCH_TEST_TLS_DATABASE_URL` and `ORCH_TEST_TLS_ROOT_CERT`. CI does not set them, so run it by hand.
  - `disable` is plain. `prefer` and `require` take an untrusted certificate.
  - Without `sslrootcert`, neither verifying mode does.
  - `verify-ca` accepts an address the certificate does not name, and `verify-full` does not.
  - On a plain server `prefer` falls back and `require` does not.
- **`tests/pool.rs`** needs `ORCH_TEST_DATABASE_URL`. A pool on its own runtime is closed, and its tasks are awaited with `ended_within(LINGER)`. The runtime is then dropped. Every connection must have ended with `Terminate`, as a forwarder between pool and server records.
