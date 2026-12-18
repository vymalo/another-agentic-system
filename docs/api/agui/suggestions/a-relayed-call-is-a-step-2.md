# AG-UI binding: Suggestions (7 of 8)

[All parts](../suggestions.md)

| Member | Value |
|---|---|
| `icon` | `mcp-server:<id>`: the id of the server, which the screen resolves with the `icon` of `GET /api/tool-servers` (a `data:` URI the deployment configured, or a generic icon). Only the orchestrator may name it |
| `kind`, `label` | `tool`, `<server name> · <tool>` |
| `input` | the call's arguments, at most 4096 bytes serialized, credentials redacted ([ADR 0030](../../../architecture/09-architecture-decisions.md)) |
| `output` | the result's text, at most 8 KiB (`truncated` and `bytes` say when it was cut), or the error the server gave (`error: true`) |
| `state` | `running` on the start, then `completed`, `failed` (`detail` the public error, no credential) or `canceled` |
| `id`, `path` | `tool-<the agent's call id>` (one id for the retries of one call), nested under the agent's own step when the agent named it (`parentStepId`), else at the top; attributed to the subagent of the agent whose call it is |
