# A2A extension: UI catalog (v2): 8. What the web does with a surface (8 of 11)

[All parts](../8-what-the-web-does-with-a-surface.md)

The first two hashes are the ones ADR 0075 quotes. What they say:

- **The envelope.** Every agent-to-renderer message and every action has `"version": {"const": "1.0"}`. The operations
  are `createSurface`, `updateComponents`, `updateDataModel`, `deleteSurface`, `callRendererFunction` and
  `agentFunctionResponse`. `createSurface` requires only `surfaceId`; `catalogId`, `components`, `dataModel`,
  `sendDataModel` and `metadata` are optional, and there is no `theme`. `updateDataModel` requires `value`
  (`agent_to_renderer.json`).

- **A component** is `ComponentCommon` (`id` required; `@catalogId`, `@accessibility`, `@metadata`) with the catalog's
  schema and `unevaluatedProperties: false`; its `component` is never `Surface` (`agent_to_renderer.json`,
  `common_types.json`).

- **An action** has `name`, `surfaceId`, `sourceComponentId`, `timestamp` (`date-time`) and `context` (an object), all
  required, and optional `userMessage` and `metadata`; the message has exactly two members, `version` and one of `action`,
  `callAgentFunction`, `rendererFunctionResponse` or `error` (`renderer_to_agent.json`).
