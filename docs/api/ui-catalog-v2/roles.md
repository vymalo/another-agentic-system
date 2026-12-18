# UI catalog v2: who does what


- **Web:** owns the catalog (`catalog.json`, its `version` and digest). It sends it at conversation start and when a newer one exists. It validates every surface against it and refuses visibly what it cannot draw ([section 8](8-what-the-web-does-with-a-surface.md#8-what-the-web-does-with-a-surface)).
- **Orchestrator:** checks the catalog as a document without interpreting it, and records it once per digest as a `ui_catalog` event. It tells the agent the thread's current catalog on each message and serves the refetch (`get_ui_catalog` on [thread tools](../thread-tools-v1.md)).
- **Agent:** lists this extension and A2UI v1.0 in its card and turns the catalog into something its model can call. It emits v1.0 surfaces naming our `catalogId` only in a turn that offers them, and refetches when its copy may be stale.
