# A2A extension: access tier (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/access-tier/v1`
- **Status:** 🧪 experimental · The orchestrator, the web and adam's coder are built. The owner has yet to confirm the settled questions, notably that a role has no cap by default.
- **Decided in:** [ADR 0061](../architecture/09-architecture-decisions.md), [ADR 0008](../architecture/09-architecture-decisions.md).

A person says, for one message, how much the agent may do alone: one of four words. The agent keeps to it and passes nothing to its children. An agent whose card does not list the extension gets the plain request, with no web control.

![A message sent under the plan tier](access-tier-v1/flow.svg)

- [Who does what](access-tier-v1/who-does-what.md), 1-2: [the card](access-tier-v1/card.md), [activation](access-tier-v1/activation.md)
- 3-4: [the four tiers](access-tier-v1/tiers.md), [the message](access-tier-v1/message.md), [how the agent reads it](access-tier-v1/agent-reads-the-tier.md)
- 5: [the agent's duties](access-tier-v1/agent-duties.md)
- 6: [orchestrator messages](access-tier-v1/orchestrator-messages.md), [carrying the cap](access-tier-v1/carrying-the-cap.md), [children and mentions](access-tier-v1/children-and-mentions.md)
- 7: [checks](access-tier-v1/checks.md), [no tier named](access-tier-v1/no-tier-named.md), [at the send](access-tier-v1/at-the-send.md)
- 8: [roles](access-tier-v1/roles.md), [the web chip](access-tier-v1/web-chip.md)
- 9: [security](access-tier-v1/security.md), [adam's coder](access-tier-v1/example-coder.md)
- [As built](access-tier-v1/as-built.md), [conformance](access-tier-v1/conformance.md), [verified](access-tier-v1/verified.md)
