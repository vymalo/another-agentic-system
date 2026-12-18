# A2A extension: usage (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/usage/v1`
- **Status:** ✅ built · on both sides: the orchestrator and web ([ADR 0056](../architecture/09-architecture-decisions.md)) and the agent (adam-rs ADR 0032, pinned by [ADR 0014](../architecture/09-architecture-decisions.md)).
- **Extended** with `sandbox` ([section 5](usage-v1/5-the-sandbox.md#5-the-sandbox)) and the ids of [the call report](usage-v1/call-ids.md). *Unverified* against a released agent: `billingId`, `responseId`, and `sandbox` in a real run pod.
- **Defined by:** the orchestrator. **Used by:** adam agents (the coder, the folder agents). The pattern is [ADR 0008](../architecture/09-architecture-decisions.md); step ids are [steps/v1](steps-v1.md)'s.

## Purpose

An agent tells its client the tokens each model call cost, and the task's cost when it ends. A screen can then show how full the context is and what a thread spent, sub-agents apart. The counts follow AG-UI 1.0's `TokenUsage` exactly, so they pass unconverted.

An agent that does not list the extension reports nothing, and the screen shows no gauge.

## More

- [Who does what](usage-v1/roles.md)
- [The card and activation](usage-v1/card.md)
- [The call report](usage-v1/call-report.md), [ids](usage-v1/call-ids.md), [urgency](usage-v1/urgency.md)
- [The totals](usage-v1/totals.md), [the client kind](usage-v1/client-kind.md)
- [The sandbox, and what the orchestrator does](usage-v1/5-the-sandbox.md)
- [The conversation's month](usage-v1/6-the-conversations-month.md), [small jobs](usage-v1/7-small-jobs.md)
