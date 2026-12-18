# AG-UI run input keys: the thread and the run

Part of the [AG-UI binding](../agui.md). Keys of `forwardedProps`, each checked before any write.

| Key | On | Effect and where it shows |
|---|---|---|
| `vymalo.gate` | a run | Asks for the verification gate ([Verification](verification-the-gate/verification-the-gate.md#verification-the-gate)). |
| `vymalo.uiCatalog` | a run | The UI's component catalog: the `ui_catalog` event, `thread.uiCatalog` in the state ([ADR 0023](../../architecture/09-architecture-decisions.md), [catalog](locale/commands-3.md#the-ui-catalog)). |
| `vymalo.tools` | the run that creates a thread | Attaches MCP servers: events `tools_attached` and `tools_detached`, `thread.tools` ([ADR 0024](../../architecture/09-architecture-decisions.md), [how](suggestions/suggestions-3.md#attaching-mcp-servers)). |
| `vymalo.fork` | the run that creates a thread | A fork made with its first message ([ADR 0042](../../architecture/09-architecture-decisions.md), [how](forks/a-fork-made-with-its-first-message.md#a-fork-made-with-its-first-message)). |
