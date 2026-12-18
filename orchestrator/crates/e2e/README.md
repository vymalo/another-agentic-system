# orch-e2e

This crate holds end-to-end tests only. They cover the AG-UI routes, the resource API, the dispatcher and the A2A adapter. They run against an in-process fake A2A agent over real HTTP, on the in-memory store and on Postgres. The library is empty and everything is under `tests/`. There are no Cargo features.

The integration layer above all other crates ([`orch-api`](../api/README.md), [`orch-app`](../app/README.md), [`orch-agent-a2a`](../agent-a2a/README.md), [`orch-agent-adam`](../agent-adam/README.md), [`orch-store-postgres`](../store-postgres/README.md), [`orch-testsupport`](../testsupport/README.md)), all dev-dependencies. It defines no port or API (`publish = false`).

`tests/common/mod.rs` is the shared harness, `World` and `Node`. A test creates and continues threads over the AG-UI run route (`Chat::create_thread`, `Chat::follow_up`), as a consumer does. The log as the core wrote it has no HTTP route, so `Chat::events` reads it in-process (a client from `TestInstance::chat`). Each scenario runs as two tests, `<name>::memory` and `<name>::postgres`.

- [The harness](docs/harness.md)
- [Environment variables](docs/env.md)
