# The orchestrator's configuration file: agents (2 of 15)

[All parts](../agents.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `agents.registry.url` | `http(s)` URL without credentials; a build without `registry-platform` refuses it (78). **Who may use an agent it lists is the item's `audience`, not `agents.file` or a role's `agents` alone** ([ADR 0045](../../../architecture/09-architecture-decisions.md), [who may use a platform agent](../roles-and-permissions/roles-and-permissions-15.md#who-may-use-a-platform-agent)): an item with none is for administrators only | `AGENT_REGISTRY_URL` | now. Chart: `orchestrator.agents.registry.url` |
| `agents.registry.token` | **secret**, none | `AGENT_REGISTRY_TOKEN` | now. Chart: `orchestrator.agents.registry.tokenProperty`, the AWS property mounted as a `{ file }` |
| `agents.registry.agentToken` | **secret**, none | `AGENT_REGISTRY_AGENT_TOKEN` | now |
| `agents.registry.timeoutSecs` | 1 to 60, `3` | `AGENT_REGISTRY_TIMEOUT_SECS` | now |
| `agents.registry.maxAgeSecs` | 1 to 3600, `60` | `AGENT_REGISTRY_MAX_AGE_SECS` | now |
| `agents.sleep.wakeTimeoutSecs` | 1 to 300, absent by default and then the deployment never wakes an agent; how long a dispatch waits for a sleeping agent before the thread fails with a readable message ([ADR 0096](../../../architecture/09-architecture-decisions.md)) | — | proposed |
