# Event transcripts: producer and consumers

Part of [golden event transcripts](../README.md).

- **Producer:** `orchestrator/crates/e2e/tests/golden.rs` (`transcripts_match_docs_api_examples`) runs each script through the real application, dispatcher and A2A adapter and fails on a difference. The first message enters through `App`, so the log holds no consumer ids (the `a2ui` action and the `verify-*` runs use the AG-UI run route). `orch-api`'s `tests/contract.rs` validates every event against the `Event` schema. Regenerate with `UPDATE_GOLDEN=1 cargo test -p orch-e2e --test golden`.
- **Consumers:** `web/mock/golden.test.ts` drives every scenario through the mock server's AG-UI routes and requires the connect stream to equal `agui/<name>.agui.json`.
  - It covers `a2ui` (surface, question, answer through `forwardedProps.a2uiAction`), the four `verify-*` and `ci`.
  - The mock plays the verifier as a subagent and plays the CI reports.
  - The web renders the AG-UI goldens, not these logs.
