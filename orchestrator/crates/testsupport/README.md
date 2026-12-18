# orch-testsupport

Test-only helpers shared by the adapter and end-to-end tests. They are an in-process fake A2A agent, a test instance of the orchestrator over real HTTP, and small HTTP/SSE clients. Nothing ships (`publish = false`, not in the image). Its helpers panic on failure, by design. It has no features.

A dev-dependency of [`orch-agent-a2a`](../agent-a2a/README.md), [`orch-e2e`](../e2e/README.md) and the [`orchestrator`](../../bin/orchestrator/README.md) binary's tests. It depends on [`orch-app`](../app/README.md), [`orch-api`](../api/README.md), [`orch-ports`](../ports/README.md) and [`orch-surface-agui`](../surface-agui/README.md), which `TestInstance` mounts like the default `ORCH_SURFACES=agui`. It also uses `a2a-server-lf` (the fake agent) and `rmcp`. The `rmcp` client serves the `thread-tools` script and its server side serves `FakeToolServer`. The `testkit` feature of `orch-ports` gives the journal's `SeenRequest`.

See: [Fake agent options and tests](docs/fake-agent.md).
