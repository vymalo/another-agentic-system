# Overview and roles

An agent learns which components the screen can draw and asks and answers through them. It keeps working when the chat opens in a newer or older UI. It uses only the A2A card, message metadata, A2UI's capabilities and one MCP tool. The catalog goes to the agent once and is refetched when it may be stale. An agent that lists no extension gets A2UI capabilities for the basic catalog only. Facts about A2UI and MCP are marked *verified* or *unverified* on [what was verified](../web/verified.md).

| Part | Does |
|---|---|
| **Web** (defines the catalog) | owns `catalog.json`, its `version` and digest; sends it at conversation start and when newer; validates every surface against it ([web rules](../web/web-rules.md)) |
| **Orchestrator** (carries it) | checks the catalog as a document, records it once per digest as a `ui_catalog` event, tells the agent on each message, serves the refetch (`get_ui_catalog` on the [thread tools](../../thread-tools-v1.md)) |
| **Agent** (uses it) | lists the extension, turns the catalog into model calls (a tool per component, or one `show` tool whose schema is the catalog), emits surfaces naming our `catalogId`, refetches when stale |
