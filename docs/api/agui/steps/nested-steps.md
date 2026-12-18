# Nested steps

The log keeps an agent's work as `agent_step` events that carry their **path**, the chain of step ids a step runs under (ADR 0025, [`steps-v1.md`](../../steps-v1.md)). The projection shows the tree with what AG-UI 1.0 has. A **sub-agent step is a subagent** of the run, nested under the one it runs in (`SUBAGENT_STARTED.parentSubagentRunId`). **Every step is an activity**, `vymalo.step`, attributed to the subagent that encloses it. A client that knows nothing of steps still gets the subagents; one that does draws the tree from `path`.

![Steps as subagents and activities](nested-steps.svg)

| Log event | Frames |
|---|---|
| `agent_step{phase:start, kind:subagent}` | `SUBAGENT_STARTED{subagentRunId:"sub-step-<seq>", name:label, parentSubagentRunId:<enclosing>, metadata:{"vymalo.actor"}}` → the step's `vymalo.step` snapshot, attributed to the **enclosing** subagent (the step of the one that runs it) |
| `agent_step{start}` of another kind; any `update` | The `vymalo.step` snapshot, `replace:true`, the same `messageId` for every event of the step. Its children carry the step's own `subagentRunId` |

The **enclosing subagent** of a step is the nearest ancestor in its `path` whose subagent is open, else the agent's invocation. A sub-agent step's `parentSubagentRunId` is its enclosing subagent when it starts, said again to a client that joins.

`metadata["vymalo.actor"]` on a step's frames is the actor that reported it. That is the agent. For a step the orchestrator reports itself (a relayed tool call, an agent it asked), it is the actor it names.
