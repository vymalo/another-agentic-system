# A2A extension: thread tools (v1): ask_agent, part 10

Part 10 of [A2A extension: thread tools (v1): ask_agent](ask-agent.md).

*As built, the `agent.invoke` row.* A role is a claim of a request's credential and is never stored. An ask is made by an agent while the person is not in the room. So the orchestrator cannot ask the person's own roles at that moment. The mention was checked against them when it was written. What is checked again is the deployment's: **some role of the policy lets its holders invoke the agent** (`Policy::any_role_may_invoke`). So an agent the configuration no longer names for any role is refused for everybody ("the person may not use that agent", 403 at `App::ask`). The registry still lists it (422 "agent '<id>' is no longer listed"; a registry that cannot answer is a retry). The agent's **audience** ([ADR 0045](../../architecture/09-architecture-decisions.md)) is asked the same way, as *could anyone?*: an agent a registry lists with no audience is for administrators only. Is refused here with the same 422 when no role of the policy holds `admin`. The person's own roles were asked against the audience when they mentioned it.

Next: [part 11](ask-agent-11.md).
