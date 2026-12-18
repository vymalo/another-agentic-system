# The edge client

- `edge_client` reads `x-edge-kind` (one of `phone`, `desktop`, `web`, `agent`, else absent) and `x-edge-device` (1 to 128 of letters, digits, `.`, `_`, `-`, else absent) as `orch_core::EdgeClient`. No other authenticator sets it. The application records it with the thread and job; the device is personal data and stays in the job's ledger.

**Tests** (`cargo test -p orch-auth-edge`): `src/lib.rs` unit (the person, every refusal, the sentinel, the stamp's client); `tests/http.rs` over real HTTP through the identity layer of `orch-api`: a stamp is the person with the default role; no or a broken stamp is 401; a refused token is never reconsidered as a stamp; the proxy-header mode ignores a stamp; a stamped request's thread answers its `clientKind`, never the device, and `/metrics` counts the kind.
