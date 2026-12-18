# Signed requests to a tool server (v1): Time, part 16

Part 16 of [Signed requests to a tool server (v1): Time](time.md).

| Where | What it proves |
|---|---|
| `orch-signed-request` (`tests/cratestack.rs`, in the workspace's tests) | with `cratestack-cose` 0.17.2 used directly: the real `open_claims` opens what the orchestrator signs, with the contract's `typ`, an empty `external_aad` and the five members in order; the library's own Ed25519 signer writes the bytes of the vector; the reference verifier accepts what that signer signs and names another `typ` as the wrong one. **Until 2026-11-28 (ANR-1342)** these were a crate of its own, `orchestrator/crates/signed-request/interop`, with its own `Cargo.lock`, toolchain file and CI job `signed-request-interop`, and the orchestrator's writer was its own code |
