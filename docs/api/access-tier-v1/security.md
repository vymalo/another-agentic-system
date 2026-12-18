# Access tier: 9. Security

Part of [access tier (v1)](../access-tier-v1.md).

- **A promise, not a boundary.** The orchestrator cannot see inside a task. A deployment that needs a boundary gives the agent a credential that cannot do the thing: a read-only token for a `plan`-only agent.
- **A tier only narrows.** It never grants what the deployment withheld: the credential, a GitHub App's granted permissions, branch protection and the coder's `CREATE_REPO_OWNERS` apply at every tier.
- **Only the person's message sets it** ([rule 4](agent-reads-the-tier.md)). Messages sent on the thread's behalf carry the person's last tier and never a higher one ([section 6](orchestrator-messages.md)). MCP, webhooks and timers cannot choose one. A capped person who names none is not run above the cap ([section 7](no-tier-named.md)).
- **`bypass` is explicit,** per message, and a role can forbid it.
- **The echo is read as one of four words.** Anything else is dropped and counted (`access_tier_echoes_dropped_total`), and never fails a task.
