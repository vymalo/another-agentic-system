# Thread tools: the `agent.invoke` check of an ask

Part of [`ask_agent` refusals](ask-agent-refusals.md).

**The `agent.invoke` row.** A role is a claim of a request's credential and is never stored, and an ask is made while the person is not in the room, so their roles cannot be asked then (the mention was checked against them when written). What is checked again is the deployment's: some role of the policy lets its holders invoke the agent (`Policy::any_role_may_invoke`), else "the person may not use that agent" (403 at `App::ask`). The registry must still list it (422). The agent's audience ([ADR 0045](../../architecture/09-architecture-decisions.md)) is asked as "could anyone?": an agent with no audience is for administrators only, refused with the same 422 when no role holds `admin`. Both checks apply only to a mentioned agent and a call that is not a repeat: a repeat is answered from the ledger.
