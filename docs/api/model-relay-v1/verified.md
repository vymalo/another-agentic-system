# Model relay: verified and unverified

Part of [model relay (v1)](../model-relay-v1.md).

**Verified in this repository (2026-10-11):** the named endpoints and their `baseUrl` (up to, not including, `/chat/completions`), and timeout ([`config.md`](../config.md), `orchestrator/crates/model-openai/README.md`). The thread token and endpoint rules reused from [`thread-tools-v1.md`](../thread-tools-v1.md); the `model_usage` event ([ADR 0056](../../architecture/09-architecture-decisions.md)). The person's pick is covered by `model-pick/v1` and adam's `reasoning/v1`, verified 2026-12-05 against the pinned adam-rs (`crates/adam-a2a/src/extensions.rs`).

**Unverified:**

- The names of the usage members, the usage-bearing last chunk of `stream_options.include_usage` and OpenAI's exact error envelope. Its reference answered 403 to the fetch tool on 2026-10-11.
- That the gateways of ADR 0005 (EAIG, AISIX) pass `stream_options` and report usage alike.
- That the gateway serves `/chat/completions` for a call signed with a leaf, as it serves the Responses API.
- Provider-specific reasoning field names.
