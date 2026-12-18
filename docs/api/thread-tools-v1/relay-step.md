# Thread tools: the step of a relayed call

Part of [attached servers](attached-servers-and-the-relay-slice-8.md).

For a tool that says `reportsStep`, the orchestrator records a step per call. It uses the input an agent's step takes (`Input::Step`, [`steps-v1.md`](../steps-v1/5-in-ag-ui.md)) and attributes the step to the calling agent.

- It has `kind: tool`, `label` `"<server name> · <tool>"` and `icon: "mcp-server:<id>"` (an agent cannot claim that icon).
- It starts `state: running` and ends with the same id and `completed`, `failed` or `canceled`. On failure `detail` is the public error, at most 200 characters.
- There is exactly one step per call.

The step carries its `input` and `output` ([ADR 0030](../../architecture/09-architecture-decisions.md), which overrides the earlier plan to log neither). The call's arguments and the result's text, under the same bounds and redaction, and no credential in either. The agent gets the whole result (up to 256 KiB). The step keeps 8 KiB. A step that cannot be committed (a busy store) is logged and does not fail the call.

This makes the rule of [`steps-v1.md`](../steps-v1/3-the-report.md) enforceable: an agent seeing `reportsStep: true` knows the orchestrator reports the call. The orchestrator does not merge or drop a step an agent reports, since steps are the agent's data. So an agent reporting one anyway has two lines on screen.
