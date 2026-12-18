# A2A extension: network tier (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/network-tier/v1`
- **Status:** 🚧 planned · **accepted 2026-11-26**, nothing built. ADR decisions 1 to 10 are accepted. Status codes, error texts and configuration keys stay proposed. Amendments: **`allow-list` is the deployment's list, never the person's**, and **a tier the agent cannot enforce is not listed on its card**.
- **Decided in:** [ADR 0062](../architecture/09-architecture-decisions.md), pattern [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** the orchestrator, like the [access tier](access-tier-v1.md). **Used by:** agents that run code or fetch.

## Purpose

A person says, **for one message**, how much network what the agent runs may reach: `offline`, `allow-list` or `open`. Nothing is passed to its children.

The tier governs what the agent **runs and fetches** (a build, an install, a script, a fetch tool), not the agent's own channels. Those are its model endpoint, the thread-tools and [`model-relay/v1`](model-relay-v1.md) endpoints, and the [`uploads/v1`](uploads-v1.md) files host.

An agent that does not list the extension is unchanged.

More: [who does what](network-tier-v1/roles.md), [the flow](network-tier-v1/flow.md), [card and activation](network-tier-v1/card.md), [the tiers](network-tier-v1/tiers.md), [the message](network-tier-v1/message.md), [duties](network-tier-v1/duties.md), and [sections 6 to 9](network-tier-v1/6-sub-agents-nothing-is-passed-down.md#6-sub-agents-nothing-is-passed-down) (sub-agents, orchestrator, roles, security).
