# orch-testsupport

Test-only helpers shared by the adapter and end-to-end tests: an in-process fake A2A agent, a test instance of the orchestrator over real HTTP, and small HTTP/SSE clients. Nothing ships (`publish = false`, not in the image). Its helpers panic on failure, by design. No features.

A dev-dependency of [`orch-agent-a2a`](../agent-a2a/README.md), [`orch-e2e`](../e2e/README.md) and the [`orchestrator`](../../bin/orchestrator/README.md) binary's tests. It depends on [`orch-app`](../app/README.md), [`orch-api`](../api/README.md), [`orch-surface-agui`](../surface-agui/README.md) (mounted by `TestInstance`, like the default `ORCH_SURFACES=agui`), [`orch-ports`](../ports/README.md), `a2a-server-lf` (the fake agent), `rmcp` (its client, for the `thread-tools` script; its server side, for `FakeToolServer`) and `orch-ports`' `testkit` feature (the journal's `SeenRequest`).

See: [Fake agent options and tests](docs/fake-agent.md).
