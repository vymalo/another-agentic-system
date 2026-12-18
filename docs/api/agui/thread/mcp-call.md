# A relayed call is a step

A call of a relayed tool (`<server>__<tool>` on the thread's endpoint) is reported by the orchestrator as **one step** ([`steps-v1.md`](../../steps-v1/5-in-ag-ui.md)). It has the same two `agent_step` events and `vymalo.step` activities as any tool step ([nested steps](../steps/nested-steps.md)), with:

| Member | Value |
|---|---|
| `icon` | `mcp-server:<id>`: the server's id, which the screen resolves with the `icon` of `GET /api/tool-servers` (a `data:` URI the deployment configured, or a generic icon). Only the orchestrator may name it |
| `kind`, `label` | `tool`, `<server name> · <tool>` |
| `input` | the call's arguments, at most 4096 bytes serialized, credentials redacted (ADR 0030) |
| `output` | the result's text, at most 8 KiB (`truncated` and `bytes` say when cut), or the server's error (`error: true`) |
| `state` | `running` on the start, then `completed`, `failed` (`detail` the public error, no credential) or `canceled` |
| `id`, `path` | `tool-<the agent's call id>` (one id for the retries of one call), nested under the agent's own step when the agent named it (`parentStepId`), else at the top. Attributed to the subagent of the agent whose call it is |

Example: `vymalo.step` `{id: "tool-<call id>", kind: "tool", label: "Web search · echo", state: "running", icon: "mcp-server:websearch", input: {…}, path: [], at, startedAt}`, then `state: "completed", output: {text: "…"}`.

An agent does not report a step of its own for such a call (the tool says `reportsStep: true`), so the screen draws it once.
