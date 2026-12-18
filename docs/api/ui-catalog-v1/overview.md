# UI catalog v1: purpose and roles

Let an agent learn which components the screen can draw, answer and ask through them, and keep working across UI versions, **using only the A2A card, message metadata, A2UI's capabilities and one MCP tool**. The components are the web's. Their parameters are all that changes from message to message, so the catalog goes to the agent once and is refetched when it may be stale. An agent that does not list the extension gets A2UI capabilities for the basic catalog and nothing else.

## Who does what

- **Web:** owns the catalog (`catalog.json`, its `version` and digest), sends it at conversation start and when a newer one exists, validates every surface against it and refuses visibly what it cannot draw.
- **Orchestrator:** checks the catalog as a document, records it once per digest as `ui_catalog`, tells the agent the thread's current catalog on each message, serves the refetch (`get_ui_catalog` on [thread tools](../thread-tools-v1.md)).
- **Agent:** lists the extension, turns the catalog into model tools (one per component, or one `show` tool whose schema is the catalog), emits surfaces naming our `catalogId`, and refetches.

A thread's catalog moves only forward. Older catalogs stay in the log and never become current.

