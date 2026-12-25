# orch-ports: a person's own cloud agents

The ports of ADR 0131. Rest of the crate: [README](README.md).

- **`CloudAgents`** is the platform's side: `create`, `list`, `update`, `delete` for one owner, never another. The platform keeps the running agent and counts the agents; a create carries the limit when the deployment has one. `update(owner, account, id, form)` keeps the id and refuses another kind (`Invalid`). `CloudAgentsError` classes every variant; `Limit { limit, in_use }` is `Rejected`.
- **`CloudAgentStore`** is the orchestrator's own row of each agent (`insert`, `update`, `list`, `delete`) and the lock of one person's writes. `lock(owner, wait)` answers a guard that frees the lock on drop, or `Busy` past `wait` (30 s, `CLOUD_AGENT_LOCK_WAIT`).
- **`CloudAgentSharing`** keeps the invitations to an agent and the members they made (amendment 13): `invite`, `invitations`, `revoke_invitation`, `accept_invitation`, `members`, `shared_with`, `forget_member`. One row is an invitation and the membership it became; revoking deletes it. It holds the digest of a code, never the code. The rows go with the agent.
- **`TierSource`** says a person's tier; `StampTier` reads the edge's stamp; `FixedTier` is the test double.
- Doubles: `MemoryCloudAgents`, `MemoryCloudAgentStore`. Testkits: `cloud_agents_conformance!`, `cloud_agent_store_conformance!`, `cloud_agent_sharing_conformance!`. `PgCloudAgents`, `SqliteStore` and `MemoryCloudAgentStore` implement the store and the sharing.
- **`AgentAudience::Owner(AgentOwner)`** (amendment 12): only the person with that owner key meets the agent. `AgentOwner::of(&UserId)` moved here from `Provisioning::owner_of`, same bytes. **`AgentAudience::Shared { owner, members }`** (amendment 13) is what the application makes of it for an agent with members; no registry builds one. A `match` on `AgentAudience` needs both arms.
