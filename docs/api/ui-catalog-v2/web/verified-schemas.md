# What the A2UI v1.0 files say: messages and actions

- **The envelope.** Every agent-to-renderer message and action has `"version": {"const": "1.0"}`. Operations: `createSurface`, `updateComponents`, `updateDataModel`, `deleteSurface`, `callRendererFunction`, `agentFunctionResponse`. `createSurface` requires only `surfaceId` (`catalogId`, `components`, `dataModel`, `sendDataModel`, `metadata` optional; no `theme`); `updateDataModel` requires `value`.
- **A component** is `ComponentCommon` (`id` required; `@catalogId`, `@accessibility`, `@metadata`) with the catalog's schema and `unevaluatedProperties: false`; its `component` is never `Surface`.
- **An action** has `name`, `surfaceId`, `sourceComponentId`, `timestamp` (`date-time`), `context` (an object), all required, and optional `userMessage` and `metadata`; the message is `version` plus one of `action`, `callAgentFunction`, `rendererFunctionResponse`, `error`.
