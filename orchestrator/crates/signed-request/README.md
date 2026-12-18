# orch-signed-request

The signed requests to a tool server ([`signed-tool-requests-v1`](../../../docs/api/signed-tool-requests-v1.md), [ADR 0080](../../../docs/architecture/09-architecture-decisions.md)). A `Signer` turns one HTTP request to a tool server into the header `Tool-Request-Claims`. A tagged `COSE_Sign1` (Ed25519) in the claim object profile of `cratestack-cose` 0.17.2, which `cratestack_cose::open_claims` verifies. The protected header carries the CWT claims `aud`, `exp`, `iat`, `cti`. The payload binds the request (method, path, SHA-256 of the exact body bytes, the thread and the thread's owner).

**Pure**: no I/O and no clock (every function needing the time takes it), so tests pin the exact bytes. Signing and verifying are `async` because `cratestack-cose`'s are; they wait for nothing and need no particular runtime.

Depends on `cratestack-cose` (the claim object: `sign_claims`, `open_claims`, the thumbprint) and `aws-lc-rs` (the key and signature; already in the tree as rustls' provider). Also `sha2`, `base64`, `getrandom`, `serde_json`, `uuid` and `zeroize`. On no other workspace crate. [`orch-tools-mcp`](../tools-mcp/README.md) signs each request of a session with it. The binary reads a signing key with it at startup (feature `tool-relay`). So a key that is not one stops the process.

- [API at a glance](docs/api.md), [the receiving side](docs/verify.md)
- [Tests](docs/tests.md), [cratestack tests](docs/cratestack-test.md)
- [How the library is used](docs/library.md)
