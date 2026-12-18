# How the library is used

`cratestack_cose::sign_claims` writes the claim object and `open_claims` opens it. The key reaches the library through `ExternalSigner::ed25519`, so the private key stays in `aws-lc-rs`, and the library checks each signature against the public key before use. This crate owns the payload, the contract's limits and the checks around the two calls. A known-answer test pins the bytes, so a library version that writes others fails it. Until 2026-11-28 the crate had its own writer ([ADR 0080, amendment](../../../docs/architecture/09-architecture-decisions.md)).
