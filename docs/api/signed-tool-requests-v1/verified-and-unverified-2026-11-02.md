# Signed requests to a tool server (v1): Verified and unverified (2026-11-02)

This page is part of [Signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

## Verified and unverified (2026-11-02)

| Claim | Status |
|---|---|
| The claim object is the `cratestack-cose` v0.17.2 format described above (header labels, CWT claims `aud`/`exp`/`iat`/`cti` only, `typ` mandatory, empty unprotected header, empty `external_aad`) | **Verified 2026-11-02** by reading `crates/cratestack-cose/src/claims/{header,sign,open,types}.rs` and `tbs.rs` at the tag `v0.17.2` (`ec92825`), and by running the real `sign_claims` and `open_claims` on the worked example |
| `kid` is the first 8 bytes of the RFC 9679 thumbprint of the Ed25519 key | **Verified 2026-11-02**: `src/thumbprint.rs` at the tag, and the example (`34b84aeaf4b08543`) |
| A cratestack MCP guard gives an `AuthProvider` the method, the resource's path, the query and the exact body bytes, and asks `AuthProvider::credential` before the body is read when the deployment uses `ask_provider()` | **Verified 2026-11-02**: `crates/cratestack-mcp/src/streamable_http/{guard,auth,credential,presence}.rs` and `cratestack-core/src/{context,credential}.rs` at the tag |
| `cratestack-cose` 0.17.2 needs Rust 1.98 (`rust-version`); the orchestrator built on 1.94.1 when this page was written and **moved to 1.98 on 2026-11-27 (ANR-1328)** | **Verified 2026-11-02**: `cargo info cratestack-cose` and `orchestrator/rust-toolchain.toml`; **verified 2026-11-27** for the move: `orchestrator/Cargo.toml` (`rust-version = "1.98"`) and `orchestrator/rust-toolchain.toml` (`1.98.1`) |
| The orchestrator's bytes open with the real `cratestack_cose::open_claims` at 0.17.2, the real `sign_claims` writes the same bytes, and the reference verifier accepts what the real `sign_claims` writes | **Verified 2026-11-02** by running `orchestrator/crates/signed-request/interop` (4 tests, Rust 1.98.1). and by the CI job `signed-request-interop` on the pull request that brought it (#311) |
| Since 2026-11-28 the orchestrator writes the object with the real `sign_claims` (signing with `aws-lc-rs` behind `ExternalSigner::ed25519`) and the bytes of the worked example are the same | **Verified 2026-11-28** by reading `cratestack-cose` 0.17.2's published source (`src/claims/{header,sign}.rs`): the order and encoding are those above; the vector and this page's example are unchanged. **Unverified by a run** when written: the tests had not been built or run after the change |
| A tool server on cratestack verifies all of the above in the order given | **Unverified**: not built yet. The steps are the contract; the first implementation will say where this page is wrong |
| The orchestrator's clock and the server's agree within 30 seconds in the deployment | **Unverified**: an operational assumption (NTP) |
