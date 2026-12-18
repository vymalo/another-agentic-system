# Every key: the agent registry

| Key | Type, default | Replaces |
|---|---|---|
| `agents.registry.url` | `http(s)` URL without credentials; a build without `registry-platform` refuses it (78). **Who may use a listed agent is the item's `audience`**, not `agents.file` or a role's `agents` alone ([ADR 0045](../../../architecture/09-architecture-decisions.md), [who may use a platform agent](../roles/agent-audience.md)): an item with none is for administrators only | `AGENT_REGISTRY_URL` |
| `agents.registry.token` | **secret**, none | `AGENT_REGISTRY_TOKEN` |
| `agents.registry.agentToken` | **secret**, none | `AGENT_REGISTRY_AGENT_TOKEN` |
| `agents.registry.timeoutSecs` | 1 to 60, `3` | `AGENT_REGISTRY_TIMEOUT_SECS` |
| `agents.registry.maxAgeSecs` | 1 to 3600, `60` | `AGENT_REGISTRY_MAX_AGE_SECS` |
| `agents.sleep.wakeTimeoutSecs` | 1 to 300; absent: the deployment never wakes an agent. How long a dispatch waits for a sleeping agent before the thread fails with a readable message ([ADR 0096](../../../architecture/09-architecture-decisions.md)). Proposed | none |

The chart writes the registry as `orchestrator.agents.registry.url` and `.tokenProperty` (the AWS property mounted as a `{ file }`).
