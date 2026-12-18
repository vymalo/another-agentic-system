# AG-UI binding: The agent's checks artifact (8 of 14)

[All parts](../the-agent-s-checks-artifact.md)

*Built 2026-10-01 (MVP slice 5).* An agent's work has a shape (the agent, a sub-agent it delegated to, their
commands), and the log keeps it as `agent_step` events that carry their **path**, the chain of step ids a step runs
under ([ADR 0025](../../../architecture/09-architecture-decisions.md); how an agent reports them is
[`steps-v1.md`](../../steps-v1.md)). The projection shows the tree with what AG-UI 1.0 already has: a **sub-agent step is a
subagent** of the run, nested under the one it runs in (`SUBAGENT_STARTED.parentSubagentRunId`), and **every step is an
activity**, `vymalo.step`, attributed to the subagent that encloses it. A client that knows nothing of steps still gets
subagents the protocol defines; one that does draws the tree from the activities' `path`.
