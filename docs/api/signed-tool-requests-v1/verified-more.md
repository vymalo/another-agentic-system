# Signed requests: verified, continued

Part of [verified](verified.md).

| Claim | Status |
|---|---|
| `cratestack-cose` 0.17.2 needs Rust 1.98; the orchestrator moved to it on 2026-11-27 (ANR-1328) | Verified: `orchestrator/Cargo.toml` (`rust-version = "1.98"`), `rust-toolchain.toml` (`1.98.1`) |
| The orchestrator's bytes open with the real `open_claims`, and the real `sign_claims` writes the same bytes | Verified 2026-11-02 by the interop tests (Rust 1.98.1) and CI on #311. Since 2026-11-28 (ANR-1342) the orchestrator calls the real `sign_claims` (`aws-lc-rs` behind `ExternalSigner::ed25519`); the order and encoding are those above and the vector is unchanged, but that change was written without a build or run |
| A tool server on cratestack verifies all of it in the order given | Unverified: not built. The first implementation will say where this page is wrong |
| The two clocks agree within 30 seconds | Unverified: an operational assumption (NTP) |
