# Signed requests to a tool server (v1): Verified and unverified (2026-11-02), part 2

Part 2 of [Signed requests to a tool server (v1): Verified and unverified (2026-11-02)](verified-and-unverified-2026-11-02.md).

| Claim | Status |
|---|---|
| `cratestack-cose` 0.17.2 needs Rust 1.98 (`rust-version`); the orchestrator built on 1.94.1 when this page was written and **moved to 1.98 on 2026-11-27 (ANR-1328)** | **Verified 2026-11-02**: `cargo info cratestack-cose` and `orchestrator/rust-toolchain.toml`; **verified 2026-11-27** for the move: `orchestrator/Cargo.toml` (`rust-version = "1.98"`) and `orchestrator/rust-toolchain.toml` (`1.98.1`) |
| The orchestrator's bytes open with the real `cratestack_cose::open_claims` at 0.17.2, the real `sign_claims` writes the same bytes, and the reference verifier accepts what the real `sign_claims` writes | **Verified 2026-11-02** by running `orchestrator/crates/signed-request/interop` (4 tests, Rust 1.98.1). and by the CI job `signed-request-interop` on the pull request that brought it (#311) |

Next: [part 3](verified-and-unverified-2026-11-02-3.md).
