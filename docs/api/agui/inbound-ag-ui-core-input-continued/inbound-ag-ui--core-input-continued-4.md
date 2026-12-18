# AG-UI binding: Inbound: AG-UI → core input (continued) (4 of 15)

[All parts](../inbound-ag-ui-core-input-continued.md)

| `RunAgentInput` / request | Core effect |
|---|---|
| `forwardedProps["vymalo.tools"]` (ADR 0024) on a run | The MCP servers to attach to the thread the run **creates**, an array of ids (`["websearch"]`; `[]`, `null` or no member attach none). Read on every run, so one that is not an array of strings is **400** before the stream; applied only when the run creates the thread, in the same commit as the first message, after it. An id that is not a server the deployment offers for the target agent, or more than 16 distinct ones, is **422**, and nothing is created. On a run that continues a thread the member is ignored with a warning (use `PUT /api/threads/{threadId}/tools`). See [Attaching MCP servers](../suggestions/suggestions-3.md#attaching-mcp-servers) |
