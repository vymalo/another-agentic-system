# A2A extension: thread tools (v1): Attached servers and the relay (slice 8): The step of a call

Part 12 of [A2A extension: thread tools (v1): Attached servers and the relay (slice 8)](attached-servers-and-the-relay-slice-8.md).

### The step of a call

For a tool that says `reportsStep`, the orchestrator records a step for each call through the same input an agent's step
takes (`Input::Step`, [steps-v1 section 6](../steps-v1/5-in-ag-ui.md)), attributed to the calling
agent: `kind: tool`, `label` `"<server name> · <tool>"`, `icon: "mcp-server:<id>"` (an agent cannot claim that icon),
`state: running` when the call starts, and the same id again with `completed`, `failed` or `canceled` when it ends, with
`detail` the public error (at most 200 characters) when it failed. **The step carries its `input` and `output`**
([ADR 0030](../../architecture/09-architecture-decisions.md), which overrides the earlier
plan that a relayed call's arguments and results are not logged): the `input` is the call's arguments and the `output` the
result's text, under the same bounds and redaction, and **no credential is ever in either**. The agent receives the
**whole** result (up to 256 KiB); the step keeps its 8 KiB. A step that cannot be committed (a busy store) is logged and does
not fail the call. Exactly one step is reported per call.

Next: [part 13](attached-servers-and-the-relay-slice-8-13.md).
