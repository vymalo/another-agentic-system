# Core and ports

Back to [Orchestrator crates](../05-orchestrator-crates.md).

## Core and pure crates

No I/O. The core has no async code, so the compiler keeps `transition` pure.

| Crate | What it is |
|---|---|
| `orch-core` | The contract types and `transition`, the one function that decides what happens next. |
| `orch-a2a-mapping` | A2A 1.0 values to neutral agent envelopes and idempotency keys. |
| `orch-config` | The configuration file: typed keys, generated JSON Schema, validation, secrets by reference. |
| `orch-thread-token` | The HS256 token that opens a thread's tool endpoint. |
| `orch-prompt-envelope` | Checks the shape and `iat` of a person's signed prompt and hashes it. Never verifies the signature. |
| `orch-signed-request` | A `COSE_Sign1` claim that binds one HTTP request to its thread and owner. |
| `orch-svg-clean` | An allow-list sanitizer for SVG the API serves inline. |
| `orch-cell` | In-place state on a tokio watch channel, with no `std` lock (ADR 0115). |
| `orch-log-filter` | The `RUST_LOG` filter of every process. |

## Ports

| Crate | What it is |
|---|---|
| `orch-ports` | One trait per boundary (`ThreadStore`, `Wakeup`, `AgentClient`, `Authenticator`, `ChatModel`, `AgentRegistry`, `ArtifactStore`, `ToolServerClient`, `CredentialBroker`, `SecretStore` and more), with in-memory implementations and a conformance testkit behind the feature `testkit`. |
| `orch-window` | The `Window` port: a view onto what a run produces, with a URL guard, a testkit and a network-free `FakeWindow`. |
