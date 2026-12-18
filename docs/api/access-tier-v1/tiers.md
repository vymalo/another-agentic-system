# Access tier: 3. The four tiers

Part of [access tier (v1)](../access-tier-v1.md).

The list is closed and ordered by how much the agent does alone: `plan` < `edits` < `auto` < `bypass`. "Higher" means later in the list.

| Tier | Means |
|---|---|
| `plan` | Read and propose. No change to a repository or any external system. The answer is a plan the person approves by sending the next message under a higher tier. |
| `edits` | Change files, commit, push branches, open pull requests. Nothing that merges, creates, renames or deletes, and no settings. |
| `auto` | Everything the agent does in the normal course of its work, alone, merging and creating included. What cannot be undone (deleting or renaming a repository) is outside it. |
| `bypass` | Never asks for permission. Does anything the agent can do with its credentials. |

What is outside a tier, the agent does not do alone. It asks the person in a question, or declines and says which tier the act needs. `bypass` skips every question whose only purpose is permission; the agent may still ask for information.

A tier says what the agent may do, not what it can do. Its tools, credentials and the deployment's limits apply under every tier ([security](security.md)).
