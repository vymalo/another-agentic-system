# Every key: server

"Replaces" is the environment variable or flag of before. A variable that is set still wins over the file, with a warning ([variables](../file/variables.md)). A secret variable stands for a reference to itself (`ORCH_DATABASE_URL` set means `database.url: { env: ORCH_DATABASE_URL }`). `ORCH_MODEL_API_KEY` and `models.endpoints.<name>.apiKey` were removed ([ADR 0123](../../../architecture/09-architecture-decisions.md)). The orchestrator's own model calls carry the person's signed prompt and no key. A configuration that names either is refused.

| Key | Type, default | Replaces |
|---|---|---|
| `server.listen` | socket address, `0.0.0.0:8080` | `LISTEN_ADDR` |
| `server.role` | `all` \| `control-plane` \| `worker`, `all` | `ORCH_ROLE` (kept as a process override) |
| `server.instanceId` | string, `$HOSTNAME-<uuid>` | `ORCH_INSTANCE_ID` (kept as a process override) |
| `server.surfaces` | list of `agui`, `mcp`, `thread-tools`, `webhook-generic`, `webhook-github`, `webhook-github-apps`; `[agui]` | `ORCH_SURFACES` (a comma list) |
| `server.publicUrl` | origin, none; the address a link is shown under | `ORCH_PUBLIC_URL` |
| `server.shutdownGraceSecs` | ≥ 1, `15` | `SHUTDOWN_GRACE_SECS` |
