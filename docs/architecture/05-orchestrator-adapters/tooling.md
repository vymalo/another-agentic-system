# Tooling

The server binary depends on none of these. Back to [adapters](../05-orchestrator-adapters.md).

| Crate | What it is |
|---|---|
| `orch-embed` | The library composition root: `App` and the dispatcher on SQLite, no HTTP. Uses `orch-app`, `orch-store-sqlite`, `orch-agui-projection`. |
| `orch-sdk` | The Rust client of the chat API, generated from the CrateStack schemas. |
| `orch-chat-kit` | A conformance kit for the chat contract: a `ChatHome` trait and a macro that writes the tests. `orch-embed` and the HTTP edge pass it. |
| `orch-testsupport` | Test helpers: a fake A2A agent, a test orchestrator over real HTTP, small HTTP and SSE clients. |
| `orch-e2e` | End-to-end tests only; the library is empty. |
| `orch-pooler-e2e` | The `pooler-e2e-client` binary the pooler script calls, over `orch-sdk`. |
