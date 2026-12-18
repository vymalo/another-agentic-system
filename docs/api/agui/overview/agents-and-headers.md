# Agents as subagents

**Subagents.** Asked agents and child sessions are `SUBAGENT_STARTED` frames:

- an agent the thread's agent asked with `ask_agent` ([ADR 0026](../../../architecture/09-architecture-decisions.md), [`thread-tools-v1.md`](../../thread-tools-v1/ask-agent.md#ask_agent)) is a subagent named `sub-ask-<n>`. It is nested by `parentSubagentRunId` under the one that asked and has a `vymalo.ask` activity ([asked agents](../asked-agents-as-subagents/asked-agents-as-subagents.md#asked-agents-as-subagents));
- a helper session the agent opened ([ADR 0072](../../../architecture/09-architecture-decisions.md), [`child-sessions-v1.md`](../../child-sessions-v1.md)) is a subagent named `sub-session-<seq>`. It has a `vymalo.session` card and the child thread is named in its metadata ([child sessions](../asked-agents-as-subagents/child-sessions-as-subagents.md#child-sessions-as-subagents)).
