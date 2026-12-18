# Thread tools: the `agent.invoke` check of an ask

Part of [`ask_agent` refusals](ask-agent-refusals.md).

**The `agent.invoke` row.** A role is a claim of a request's credential and is never stored. An ask is made while the person is not in the room. Their roles cannot be asked then, and the mention was checked against them when written. What is checked again is the deployment's:

- Some role of the policy lets its holders invoke the agent (`Policy::any_role_may_invoke`). Otherwise the text is "the person may not use that agent" (403 at `App::ask`).
- The registry must still list the agent (422).
- The agent's audience ([ADR 0045](../../architecture/09-architecture-decisions.md)) is asked as "could anyone?". An agent with no audience is for administrators only. It is refused with the same 422 when no role holds `admin`.

Both checks apply only to a mentioned agent and a call that is not a repeat. A repeat is answered from the ledger.
