# orch-api

The HTTP edge of the orchestrator: an axum 0.8 router whose identity layer asks the `Authenticator` port. It holds RFC 9457 problems, the handlers of the resource API and health, over `orch_app::App`. Surfaces plug into it; `health_router` serves health alone. It depends on [`orch-app`](../app/README.md), [`orch-ports`](../ports/README.md) and [`orch-core`](../core/README.md), and names no adapter or surface. The binary ([`orchestrator`](../../bin/orchestrator/README.md)) mounts the surfaces `ORCH_SURFACES` names ([ADR 0012](../../../docs/architecture/09-architecture-decisions.md)).

No Cargo features. No environment variables: `AUTH_DEV_USER` is read by the binary and passed in as `AuthConfig`. Web client: [`web/`](../../../web/README.md). Tests: [`orch-e2e`](../e2e/README.md).

- [What is served](docs/served.md), [files](docs/files.md): `/rpc`, plain routes, layers.
- [Intake](docs/intake.md), [parts and the agents' listener](docs/listener.md)
- [Usage and metrics](docs/usage.md)
- [Schedules and imports](docs/schedules.md)
- [A person's links and keys](docs/person.md), [devices](docs/devices.md)
- [Cloud agents](docs/cloud-memory.md), [memory and reports](docs/memory-reports.md)
- [Admin: sign-up, blocks, profiles](docs/admin.md)
- [Hand-offs, checkpoints, account erase](docs/team-account.md)
