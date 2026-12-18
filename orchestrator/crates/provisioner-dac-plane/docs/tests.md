# Tests

**Tests:** `cargo test -p orch-provisioner-dac-plane` runs the shared provisioner conformance suite against a local TLS fixture for the Surface API and A2A gateway. It also tries a stale ETag and a rejected billing account or bearer. The ignored Surface API tests exercise the Rust client and native port against a disposable HTTPS deployment.
