# Signed requests: how this page is kept true

Part of [signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

| Where | What it proves |
|---|---|
| `orch-signed-request` unit tests | The bytes written for the worked example are exactly the ones above; every field is bound (another method, path, body, thread or owner fails); the limits; a key that does not parse |
| `orch-tools-mcp` `tests/signed.rs` | A real MCP server over HTTP speaking only `2026-07-28`, verifying every request as the check table says: handshake, listing and call each signed with a fresh `cti`; no bearer; the digest is of the wire bytes; tampering fails; the legacy path is unchanged |
| `orch-signed-request` `tests/cratestack.rs` | With `cratestack-cose` 0.17.2 used directly: the real `open_claims` opens what the orchestrator signs (the contract's `typ`, empty `external_aad`, five members in order); the library's own Ed25519 signer writes the bytes of the vector; the reference verifier accepts what that signer signs and names another `typ` as wrong |
| `tests/vectors.rs` | This page, with its linked parts, holds every value of `tests/vectors/v1.json` |

Until 2026-11-28 (ANR-1342) the interoperability checks were a crate of their own (`signed-request/interop`, with its own lockfile, toolchain and CI job). The orchestrator wrote the object with its own code.
