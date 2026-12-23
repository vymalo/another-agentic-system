# orchestrator (binary)

The composition root wires one stateless process. Its parts are the Postgres store, the A2A adapter (and, with the feature `agent-local`, local agents), the dispatcher and the inbox worker. It adds the resource API and the surfaces `ORCH_SURFACES` names (`webhook-github-apps`, from the feature `surface-webhook-github-apps` and the `webhooks.githubApps` and `provisioner` sections, serves each person's GitHub App webhooks, [ADR 0136](../../../docs/architecture/09-architecture-decisions.md)). `ORCH_ROLE` picks the halves it runs: control plane, worker or both ([ADR 0015](../../../docs/architecture/09-architecture-decisions.md)). Running it, the image and shutdown are in [`orchestrator/README.md`](../../README.md).

A worker also builds the stores that refuse or limit a person, because schedules fire and jobs run there. `src/boot/role_tests.rs` holds that; its database case needs `ORCH_TEST_DATABASE_URL`.

- [Where it sits](docs/where-it-sits.md): which crate fills which port, and the pinned `adam-host`.
- [Builders](docs/builders.md): links, push, files, `person`, `cloudAgents`.
- [Model endpoint and leaf](docs/model-and-leaf.md)
- [The agents' listener](docs/agents-listener.md)
- [`owners report`](docs/owners-report.md) and [`owners migrate`](docs/owners-migrate.md)

See also [`orch-app`](../../crates/app/README.md), [`orch-api`](../../crates/api/README.md), [`orch-e2e`](../../crates/e2e/README.md).
