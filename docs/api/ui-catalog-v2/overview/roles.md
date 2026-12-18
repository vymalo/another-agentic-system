# Who does what

The web defines the catalog, the orchestrator carries it, and agents that speak A2UI v1.0 use it. As in v1, an agent learns which components the screen can draw and answers and asks through them. It keeps working when the chat opens in a newer or older UI. It uses only the A2A card, message metadata, A2UI's own capabilities and one MCP tool. What changes is the A2UI version under it: **A2UI v1.0 only**, no second dialect. The page is written so a second client (a Flutter app, say) can implement it.

| Part | Does |
|---|---|
| **Web** | Owns the catalog (`catalog.json`, `version`, digest); sends it to the orchestrator at conversation start and when a newer one exists; validates every surface against it and refuses visibly what it cannot draw ([surfaces](../web/surfaces.md)) |
| **Orchestrator** | Checks the catalog as a document, records it once per digest as a `ui_catalog` event, tells the agent about the thread's current catalog on each message, serves the refetch (`get_ui_catalog` on the [thread tools](../../thread-tools-v1.md)) |
| **Agent** | Lists this extension and A2UI v1.0 in its card, turns the catalog into model calls, emits A2UI v1.0 surfaces naming our `catalogId` only in a turn that offers them, refetches when its copy may be stale |

Facts about A2UI are marked *verified* (date, source) or *unverified* on [what was verified](../web/verified.md).
