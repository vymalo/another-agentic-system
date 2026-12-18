# AG-UI binding: A2UI (generative UI) (4 of 14)

[All parts](../a2ui-generative-ui.md)

| Claim | A2UI v1.0 |
|---|---|
| Card extension `params` | the inner `"1.0"` object: `supportedCatalogIds?`, `acceptsInlineCatalogs?` (default `false`) |
| `version` member of every message and of an action | `"1.0"` (not `"v1.0"`: `agent_to_renderer.json` has `"const": "1.0"`) |
| Operations, one per message | `createSurface`, `updateComponents`, `updateDataModel`, `deleteSurface`, and `callRendererFunction` / `agentFunctionResponse` |
| Component shape | `{"id", "component": "Text", …}`, plus A2UI's own `@catalogId`, `@accessibility` and `@metadata` at a component's root |
| An action, back to the agent | `{"version": "1.0", "action": {"name", "surfaceId", "sourceComponentId", "timestamp", "context"}}`, all five required (and an optional `userMessage` and `metadata`, never forwarded), in a data part of the same media type |
| Basic catalog id | `https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json` |
| A catalog | `{catalogId, protocolVersion, components, …}`, `protocolVersion` exactly `"1.0"`; a v0.9 catalog cannot be used by a v1.0 runtime |
