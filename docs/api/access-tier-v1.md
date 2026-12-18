# A2A extension: access tier (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/access-tier/v1`
- **Status:** 🧪 experimental · built on every side, on mocks; `dev/tier-real-e2e.sh` (real coder) first runs in CI's `Coder E2E`. The owner has yet to confirm the ADR's six answers; names, codes and defaults are proposed.
- **Decided in:** [ADR 0061](../architecture/09-architecture-decisions.md); the pattern is [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** the orchestrator. **Used by:** agents that work under a limit the person sets (adam-coder, `adam-agent`).

## Purpose

For one message, a person says how much the agent may do alone: `plan`, `edits`, `auto` or `bypass`. The agent keeps to it. Nothing passes to its children, so switching agent vendors stays easy (owner, 2026-10-11). An agent whose card does not list the extension gets plain A2A and the web shows no control.

![One message under the plan tier](access-tier-v1/flow.svg)

## Who does what

The agent works under the named tier, never above, and says which. The orchestrator checks shape, role cap and live card, then logs and sends the tier; it enforces nothing. The web shows a composer chip only for agents that list the extension.

## Parts

- [The card and activation](access-tier-v1/card.md), [the four tiers](access-tier-v1/tiers.md), [the message](access-tier-v1/message.md).
- [Duties and own messages](access-tier-v1/5-the-agent-s-duties.md) (5, 6), [the orchestrator, roles, security](access-tier-v1/7-the-orchestrator.md) (7 to 9).
- [As built and conformance](access-tier-v1/as-built-2026-10-11.md).
