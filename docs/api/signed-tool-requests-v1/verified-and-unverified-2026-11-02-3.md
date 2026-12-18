# Signed requests to a tool server (v1): Verified and unverified (2026-11-02), part 3

Part 3 of [Signed requests to a tool server (v1): Verified and unverified (2026-11-02)](verified-and-unverified-2026-11-02.md).

| Claim | Status |
|---|---|
| Since 2026-11-28 the orchestrator writes the object with the real `sign_claims` (signing with `aws-lc-rs` behind `ExternalSigner::ed25519`) and the bytes of the worked example are the same | **Verified 2026-11-28** by reading `cratestack-cose` 0.17.2's published source (`src/claims/{header,sign}.rs`): the order and encoding are those above; the vector and this page's example are unchanged. **Unverified by a run** when written: the tests had not been built or run after the change |
| A tool server on cratestack verifies all of the above in the order given | **Unverified**: not built yet. The steps are the contract; the first implementation will say where this page is wrong |
| The orchestrator's clock and the server's agree within 30 seconds in the deployment | **Unverified**: an operational assumption (NTP) |
