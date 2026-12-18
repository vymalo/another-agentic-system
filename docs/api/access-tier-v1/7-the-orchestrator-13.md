# A2A extension: access tier (v1): 7. The orchestrator: 9. Security

Part 13 of [A2A extension: access tier (v1): 7. The orchestrator](7-the-orchestrator.md).

## 9. Security

- **The tier is a promise, not a boundary.** The orchestrator cannot see inside a task. A deployment that needs a boundary gives
  the agent a credential that cannot do the thing: a read-only token for a `plan`-only agent.
- **A tier only narrows.** It never grants what the deployment withheld: the credential, a GitHub App's granted permissions,
  branch protection and the coder's `CREATE_REPO_OWNERS` apply at every tier.
- **Only the person's message sets it** ([section 4](../access-tier-v1.md#4-the-message), rule 4). The messages the orchestrator sends on the thread's behalf carry the tier of the person's last message and never a higher one ([section 6](5-the-agent-s-duties-2.md#6-the-orchestrators-own-messages-and-sub-agents)); the MCP surface, webhooks and timers cannot choose one, and a person with a cap who names none is not run above it ([section 7](7-the-orchestrator.md#7-the-orchestrator)).
- **`bypass` is the person's explicit choice,** per message, and a role can forbid it.
- **The echo is read as one of four words.** Anything else is dropped and counted, and never fails a task.

Next: [Example: adam's coder](7-the-orchestrator-14.md).
