# orch-ports: a person's own cloud agents

The ports of ADR 0131. The crate's [README](README.md) has the rest of the crate.

`CloudAgents` is the platform's side: `create`, `list`, `update` and `delete` for one owner, never another. The platform keeps the running agent and counts the agents; a create carries the limit when the deployment has one. `update(owner, account, id, form)` changes an agent, keeps its id and refuses another kind (`Invalid`). `CloudAgentStore` is the orchestrator's own row of each agent (`insert`, `update`, `list`, `delete`). It also holds the lock of one person's writes. `lock(owner, wait)` answers a guard that frees the lock when dropped, or `Busy` past `wait` (30 s, `CLOUD_AGENT_LOCK_WAIT`). `TierSource` says which tier a person is on; `StampTier` reads the edge's stamp. The memory adapters are `MemoryCloudAgents`, `MemoryCloudAgentStore` and `FixedTier`. The testkits are `cloud_agents_conformance!` and `cloud_agent_store_conformance!`. `PgCloudAgents` (`orch-store-postgres`) and `SqliteStore` (`orch-store-sqlite`) implement the store and run its testkit.

## Changes

**`AgentAudience::Owner` and `AgentOwner::of` (ADR 0131, amendment 12, additive).** A person's own cloud agent has the audience `Owner(AgentOwner)`: only the person with that owner key meets it. `AgentOwner::of(&UserId)` is the owner key of a person, moved here from `Provisioning::owner_of` with the same bytes. A `match` on `AgentAudience` needs the new arm.

**A person's own cloud agents (ADR 0131, additive).** `CloudAgents` makes, lists and deletes the cloud agents of one owner on the
platform. The platform keeps the form and counts the agents; a create carries the person's limit only when the deployment has one.
`CloudAgentsError` has a class for every variant: `Limit { limit, in_use }` is `Rejected`. `MemoryCloudAgents` is the in-memory
platform, and `cloud_agents_conformance!` is the testkit. `TierSource` answers a person's tier for that limit. `StampTier` reads it from
the edge's stamp, and `FixedTier` is the test double. Nothing uses them yet.
