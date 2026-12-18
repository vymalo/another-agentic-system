# Thread tools: the asked agent's token and nesting

Part of [the child task of an ask](child-task.md).

- **The asked agent's token** has `caller = ask:<n>` and a `depth`.
  - It gets the attached servers allowed for it, and `ask_agent` only while its depth is below the limit. It gets no `get_ui_catalog`, no `turn_output` and no mentions metadata.
  - An ask to an agent whose card lists `thread-tools/v1` is sent with the token or not at all. With no issuer, or on a mint error, the result is `state: failed` with the reason as `error`: `NotSent`, no task ([the message](the-message.md)).
  - Its message also carries [`person`](person-member.md).
- **Nesting.** The ask is a subagent step `ask-<n>` under the asker's step. That is `parentStepId` prefixed with the task id, or the asker's `ask-<m>` for an asked agent. Its own steps nest under it ([ADR 0025](../../architecture/09-architecture-decisions.md)).
- **In AG-UI** it is a `SUBAGENT_STARTED` named after the asked agent, `sub-ask-<n>`. Its `parentSubagentRunId` is the asker's invocation, and it has a `vymalo.ask` activity ([`agui.md`](../agui/asked-agents-as-subagents/asked-agents-as-subagents.md#asked-agents-as-subagents)).
- **The gate never sees an asked agent.** Its `branch`, `checks` and pushed commits do not reach the job's gate ([ADR 0018](../../architecture/09-architecture-decisions.md)). An asked agent's surface is read and dropped, never applied or drawn. That it drew one ends the ask as a form when its task then waits.

[Continuation and forms](child-task-forms.md), [waiting and ending](child-task-ending.md).
