# Access tier: the four tiers

Part of [A2A extension: access tier (v1)](../access-tier-v1.md).

## 3. The four tiers

A closed list, ordered by how much the agent does alone: `plan` < `edits` < `auto` < `bypass`. "Higher" means later.

| Tier | Means |
|---|---|
| `plan` | Read and propose. No change to a repository or any external system. The answer is a plan; the person approves it by sending the next message under a higher tier. |
| `edits` | Change files, commit, push branches, open pull requests. Nothing that merges, creates, renames or deletes; no settings. |
| `auto` | Everything the agent does in the normal course of its work, merging and creating included. Not what cannot be undone, such as deleting or renaming a repository. |
| `bypass` | Never asks for permission. Does anything its credentials allow. |

What is outside a tier, the agent does not do alone. It asks the person, or declines and names the tier the act needs. It never does the act because its model decided so. `bypass` skips questions asked only for permission, not questions for information.

A tier says what the agent may do, not what it can do. Its tools, credentials and the deployment's limits apply under every tier ([section 9](7-the-orchestrator.md#9-security)).
