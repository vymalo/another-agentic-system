# Signed requests to a tool server (v1): Verified and unverified (2026-11-02)

This page is part of [Signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

## Verified and unverified (2026-11-02)

| Claim | Status |
|---|---|
| The claim object is the `cratestack-cose` v0.17.2 format described above (header labels, CWT claims `aud`/`exp`/`iat`/`cti` only, `typ` mandatory, empty unprotected header, empty `external_aad`) | **Verified 2026-11-02** by reading `crates/cratestack-cose/src/claims/{header,sign,open,types}.rs` and `tbs.rs` at the tag `v0.17.2` (`ec92825`), and by running the real `sign_claims` and `open_claims` on the worked example |
| `kid` is the first 8 bytes of the RFC 9679 thumbprint of the Ed25519 key | **Verified 2026-11-02**: `src/thumbprint.rs` at the tag, and the example (`34b84aeaf4b08543`) |
| A cratestack MCP guard gives an `AuthProvider` the method, the resource's path, the query and the exact body bytes, and asks `AuthProvider::credential` before the body is read when the deployment uses `ask_provider()` | **Verified 2026-11-02**: `crates/cratestack-mcp/src/streamable_http/{guard,auth,credential,presence}.rs` and `cratestack-core/src/{context,credential}.rs` at the tag |

Next: [part 2](verified-and-unverified-2026-11-02-2.md).
