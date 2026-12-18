# UI catalog v2: the handshake

1. The web runs with the message and `forwardedProps["vymalo.uiCatalog"]`: the version (9), digest and catalog, with `protocolVersion "1.0"`.
2. The orchestrator checks the document, `protocolVersion`, the digest and each component schema. It logs `ui_catalog` (version 9), then `user_message`.
3. It sends the agent the message with metadata `ui-catalog/v2 {version 9, digest, inline true}` and `a2uiRendererCapabilities "1.0"` with `inlineCatalogs [catalog]`.
4. The agent answers an A2UI v1.0 data part: `createSurface` (our `catalogId`) and `updateComponents`. The orchestrator logs `ui_surface` and projects the surface, so the web draws it.
5. The person acts: the web runs with `forwardedProps.a2uiAction` (the five members), logged as `ui_action` and sent to the same task as `[{"version": "1.0", "action": {...}}]`.
6. An agent that restarted and lost its copy calls `get_ui_catalog {knownDigest?}` on the thread tools and gets `{catalogId, version, digest, unchanged, catalog}`.

A thread's catalog moves only forward. A thread whose current catalog is v1 (version 8 or lower) moves to 9 on its next run with no migration, and its v1 catalogs stay in the log. The same digest again records nothing. An older version is recorded and never current.
