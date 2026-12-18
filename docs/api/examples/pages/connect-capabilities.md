# Connect streams: the capabilities golden

Part of [connect streams](connect-streams.md#connect-streams).

[`agui/capabilities-<agent>.json`](../agui/) is the `AgentCapabilities` document (`GET /agui/agents/{agentId}/capabilities`, [`agui.md`](../../agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)) of the end-to-end world's two agents: `coder` (its card lists release channels) and `plain` (it does not). It is a document, not a stream: the reference client has no reader, and the Rust tests validate it against `#/$defs/AgentCapabilities`.

Producer: `orchestrator/crates/e2e/tests/agui_connect.rs` (`connect_streams_match_docs_api_examples`, `capabilities_match_docs_api_examples`); `UPDATE_GOLDEN=1 cargo test -p orch-e2e --test agui_connect` regenerates them. Consumer: `tools/agui-conformance` (`connectAgent` for the stream, `runAgent` for each run).
