# Golden event transcripts: Connect streams, part 5

Part 5 of [Golden event transcripts: Connect streams](connect-streams.md).

[`agui/capabilities-<agent>.json`](../agui/) is the `AgentCapabilities` document
(`GET /agui/agents/{agentId}/capabilities`, see [`../agui.md`](../../agui/reading-a-shared-thread.md#capabilities-document)) of the two
agents of the end-to-end world: `coder` (its card lists release channels) and `plain` (it does not). Not
`*.agui.json`: it is a document, not a stream, and the reference client has no reader for it; the
Rust tests validate it against the vendored schema (`#/$defs/AgentCapabilities`).

- **Producer:** `orchestrator/crates/e2e/tests/agui_connect.rs` (`connect_streams_match_docs_api_examples`,
  `capabilities_match_docs_api_examples`); `UPDATE_GOLDEN=1 cargo test -p orch-e2e --test agui_connect`
  regenerates them; review the diff.
- **Consumers:** `tools/agui-conformance` reads the `connect-*` streams like the others, as one connect
  stream through `connectAgent` and each run alone through `runAgent`.
