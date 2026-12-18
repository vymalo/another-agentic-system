# The edge client

- `edge_client` reads `x-edge-kind` and `x-edge-device` as `orch_core::EdgeClient`. The kind is one of `phone`, `desktop`, `web`, `agent`, else absent. The device is 1 to 128 of letters, digits, `.`, `_`, `-`, else absent. No other authenticator sets it. The application records it with the thread and job. The device is personal data and stays in the job's ledger.

**Tests** (`cargo test -p orch-auth-edge`): `src/lib.rs` unit (the person, every refusal, the sentinel, the stamp's client). `tests/http.rs` over real HTTP through the identity layer of `orch-api`: a stamp is the person with the default role. No or a broken stamp is 401. A refused token is never reconsidered as a stamp. The proxy-header mode ignores a stamp. A stamped request's thread answers its `clientKind`, never the device, and `/metrics` counts the kind.
