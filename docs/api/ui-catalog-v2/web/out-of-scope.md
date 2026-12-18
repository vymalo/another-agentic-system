# Out of scope

Not in this version (ADR 0075, decision 8). A later ADR adds each.

| What | Why it waits |
|---|---|
| Function-call messages: `callRendererFunction` / `rendererFunctionResponse`, `callAgentFunction` / `agentFunctionResponse` | No catalog 9 component needs one and it declares no function. The orchestrator refuses them as unknown operations; the web sends no `callAgentFunction` |
| Data-model sync (`a2uiRendererDataModel`, `sendDataModel`) | The web does not implement it; never sent |
| Multi-catalog surfaces (`@catalogId` naming another catalog) | One catalog per surface, as in v1 |
| Catalog `functions`, `instructions`, `theme`, and `allowedParents` / `allowedChildren` | Refused in [the document](../catalog/document.md); look and feel belongs to the client, and A2UI v1.0 removed `theme` |
| An agent writing inline `createSurface` (`components`, `dataModel` in it) | The web reads it; adam writes `[createSurface, updateComponents]` |
