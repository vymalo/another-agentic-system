# orch-agent-adam

Local agents for the orchestrator: `AgentClient` over adam-rs agents in the orchestrator's own process. No default feature; a consumer names the build it links.

- **Server build** (feature `server`, [ADR 0015](../../../docs/architecture/09-architecture-decisions.md), the binary's `agent-local`): hosts adam-rs's runtime with its journal in the orchestrator's Postgres.
- **Embedded build** (feature `embedded`, ADR 0076 decision 5): the port over an application's `adam-engine` on adam's SQLite store. See [the embedded build](embedded.md).

An adapter of the `AgentClient` port in [`orch-ports`](../ports/README.md), next to [`orch-agent-a2a`](../agent-a2a/README.md). It serves an `AGENTS_FILE` entry with `transport: local`: no card URL, no network hop. It is the only crate that depends on adam-rs's runtime, A2A task backend and store crates (git dependencies pinned to one sha); the [binary](../../bin/orchestrator/README.md) links it only with `agent-local` (ADR 0007, 0015).

One `adam_runtime::Runtime` per process, driven through `RuntimeTaskBackend`; results map through [`orch-a2a-mapping`](../a2a-mapping/README.md), so idempotency keys equal the HTTP adapter's. `JournalSweep` purges finished runs after `retention.agentJournalDays`. 
- Connecting: [`postgres`, `postgres_direct`](docs/connect.md), [`connect`](docs/connect-pool.md).
- [API at a glance](docs/api.md) and an example.
- [Client behaviour](docs/client.md) and [refused sends](docs/refused.md).
- [Features and environment](docs/features.md)
- [Tests](docs/tests.md)

