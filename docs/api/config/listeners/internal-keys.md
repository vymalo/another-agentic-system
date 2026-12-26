# Every key: the internal listener

[ADR 0084](../../../architecture/09-architecture-decisions.md) serves the credential broker's run routes on their own port ([the routes](internal-and-agent-listeners.md)). `server.internal.eraser`: [an erase asked by a service](../account/account-service.md). `server.internal.blocker`: [a block asked by one](../../kill-switch/service.md). `server.internal.reportReader`: [the answer reports, read by one](../../answer-reports/service.md). `server.internal.projectReader`: [who may use a project's chat](../../shared-projects-v1/services.md#without-the-persons-credential).

| Key | Type, default | Meaning |
|---|---|---|
| `server.internal.listen` | socket address, `0.0.0.0:8081`; never `server.listen` on a port that is not 0, and a loopback address under `auth.mode: internal` (exit 78 naming the key) | Absent: no second listener |
| `server.internal.token` | **secret**, required, at least 32 bytes | The orchestrator's own bearer, to bind and unbind a run |
| `server.internal.agents` | map from an agent id (`a-z`, `0-9`, `-`, at most 63) to a **secret** of at least 32 bytes; none | Each agent's bearer: binding or unbinding is `403`, and it may read no run's lease, its own included. No two callers share a token (exit 78 naming the second key) |
| `server.internal.injector` | **secret**, at least 32 bytes, not another caller's; none | The model-credential injector's bearer: the one caller besides the orchestrator of `GET /internal/runs/{run}/lease`, and it may do nothing else. Absent: every lookup is `401` |
| `server.internal.meter` | **secret**, at least 32 bytes, not another caller's; none | The pod-minute meter's bearer ([ADR 0108](../../../architecture/09-architecture-decisions.md)): the one caller of `GET /internal/runs/{run}/account`. **Refused (exit 78) unless `auth.mode` is `jwt` and `auth.jwt.userClaim` is `sub`**. Absent: nobody may ask |
