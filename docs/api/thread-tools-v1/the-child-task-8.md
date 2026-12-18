# A2A extension: thread tools (v1): The child task, part 8

Part 8 of [A2A extension: thread tools (v1): The child task](the-child-task.md).

- **Nesting.** The ask is a **subagent** step `ask-<n>` under the step of the agent that asked (`parentStepId` when given,
  prefixed with the task id as the agent's step ids are; the `ask-<m>` of the asker, for an asked agent), and its own steps
  nest under it ([ADR 0025](../../architecture/09-architecture-decisions.md)). In AG-UI it is a
  `SUBAGENT_STARTED` named after the asked agent, `sub-ask-<n>`, whose `parentSubagentRunId` is the asker's invocation (the
  sub-agent step the call named while it is open, or `sub-ask-<m>`), with a `vymalo.ask` activity: the rows are in
  [`agui.md`](../agui/asked-agents-as-subagents.md#asked-agents-as-subagents).

Next: [part 9](the-child-task-9.md).
