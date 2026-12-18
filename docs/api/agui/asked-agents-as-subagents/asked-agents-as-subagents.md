# AG-UI binding: Asked agents as subagents (1 of 12)

[All parts](../asked-agents-as-subagents.md)

## Asked agents as subagents

**Built** (2026-10-03, [ADR 0026](../../../architecture/09-architecture-decisions.md), MVP slice 10, PR-21). The agent a
thread is addressed to may ask an agent the person mentioned to do part of the work, with the thread tool
[`ask_agent`](../../thread-tools-v1/ask-agent.md#ask_agent). The consumer sees the asked agent as a **subagent** of the one that asked, named
after it, for as long as the ask runs, and a `vymalo.ask` activity that says what was asked and how it ended.

```mermaid
sequenceDiagram
  accTitle: Interaction: asked agents as subagents
  participant O as Orchestrator
  participant B as Asked agent (A2A)
  participant U as AG-UI consumer
  O-->>U: SUBAGENT_STARTED sub-2 plain (the thread's agent works)
  O-->>U: SUBAGENT_STARTED sub-ask-1 coder (parent sub-2), ACTIVITY_SNAPSHOT vymalo.ask ask-1 (running)
  O->>B: the question, in a context of its own, token ask:1
  B->>O: a relayed tool call: an agent_step with path ask-1
  O-->>U: ACTIVITY_SNAPSHOT vymalo.step (in sub-ask-1)
  B-->>O: completed, its words
  O-->>U: ACTIVITY_SNAPSHOT vymalo.ask ask-1 (completed, answer), SUBAGENT_FINISHED sub-ask-1 (result state completed)
```
