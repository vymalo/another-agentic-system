# Who may use a platform agent

([ADR 0045](../../../architecture/09-architecture-decisions.md) decision 1.) The agents of `AGENTS_FILE` have no audience; the roles' `agents` alone decides. For an agent the platform's registry (`AGENT_REGISTRY_URL`, `agent-registry/v1`) lists, a person may read (`agent.read`) or invoke (`agent.invoke`) it only when **both** hold:

1. a role of theirs grants the permission over the agent's id (`agents`);
2. the item's `audience` holds `"*"` or a value equal byte for byte to one of the roles in the credential's roles claim (`auth.jwt.rolesClaim`). Otherwise a role of theirs holds `admin`. Roles `auth.roles` does not define count too.

An item with no `audience`, an empty one or a malformed one is for people whose roles hold `admin` only (fail closed). So a deployment reading a registry whose items carry no `audience` shows those agents to its administrators only. And `agents: ["*"]` for `user` no longer shows everything the registry lists.
