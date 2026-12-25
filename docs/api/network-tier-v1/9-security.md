# Network tier: 9. Security

Part of [the network tier extension (v1)](../network-tier-v1.md).

- **A listed tier is a boundary of the agent's deployment, not a promise.** The card lists only tiers the agent enforces (owner amendment of 2026-11-26). The orchestrator cannot see an agent that lists the extension and works above its tier. What makes it a boundary is where the agent runs: [adam's way](adams-way.md) puts the network between the agent's code and the world. A deployment that needs a boundary gives the agent's pods no route.
- **A tier only narrows.** It never grants what the network policy, the credentials or the forge's rules withheld. The metadata address and private ranges are refused at every tier.
- **Only the person's message sets it** ([section 4](message.md#4-the-message), rule 4). The MCP surface, webhooks and timers send none.
- **The servers a person attached are not governed.** The orchestrator calls them, by the person's explicit choice ([ADR 0024](../../architecture/09-architecture-decisions.md)), not the agent's code. Open question 78 asks whether `offline` should hide them.
- **The echo is read as one of three words.** Anything else is dropped and counted (`network_tier_echoes_dropped_total`), and never fails a task.
