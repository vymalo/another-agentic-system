# Signed requests: verified and unverified

Part of [signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

| Claim | Status |
|---|---|
| The claim object is the `cratestack-cose` v0.17.2 format (header labels, only `aud`/`exp`/`iat`/`cti` as CWT claims, mandatory `typ`, empty unprotected header, empty `external_aad`) | Verified 2026-11-02 by reading `crates/cratestack-cose/src/claims/{header,sign,open,types}.rs` and `tbs.rs` at tag `v0.17.2` (`ec92825`), and by running the real `sign_claims` and `open_claims` on the example |
| `kid` is the first 8 bytes of the RFC 9679 thumbprint of the key | Verified 2026-11-02: `src/thumbprint.rs` and the example (`34b84aeaf4b08543`) |
| A cratestack MCP guard gives an `AuthProvider` the method, path, query and exact body bytes, and asks `AuthProvider::credential` before the body is read with `ask_provider()` | Verified 2026-11-02: `crates/cratestack-mcp/src/streamable_http/{guard,auth,credential,presence}.rs`, `cratestack-core/src/{context,credential}.rs` |

More: [the toolchain and the unverified](verified-more.md).
