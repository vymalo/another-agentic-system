# What A2UI v1.0 says

From the [v1.0 extension specification](https://a2ui.org/specification/v1.0-a2ui-extension-specification/). The A2A binding and the card: [`ui-catalog-v2.md`](../../ui-catalog-v2.md).

| Claim | A2UI v1.0 |
|---|---|
| Media type of a part | `application/a2ui+json`, on the part (`mediaType`) and in `DataPart.metadata["mimeType"]` |
| The part's `data` | "MUST be an array of messages", processed in order, a failing message not stopping the rest |
| Extension URI; activation; capabilities | `https://a2ui.org/a2a-extension/a2ui/v1.0`. Advertising and activation are optional; activation is the `A2A-Extensions` header (the spec's examples write `X-A2A-Extensions`; both are sent). The renderer's `message.metadata["a2uiRendererCapabilities"] = {"1.0": {"supportedCatalogIds": [...], "inlineCatalogs"?}}` is per turn; card `params` are the inner `"1.0"` object (`supportedCatalogIds?`, `acceptsInlineCatalogs?`, default `false`) |
| Messages | `version` is `"1.0"` (not `"v1.0"`); one operation each: `createSurface`, `updateComponents`, `updateDataModel`, `deleteSurface`, `callRendererFunction`, `agentFunctionResponse`. A component is `{"id", "component": "Text", …}` plus A2UI's `@catalogId`, `@accessibility`, `@metadata` |
| An action back | `{"version": "1.0", "action": {"name", "surfaceId", "sourceComponentId", "timestamp", "context"}}`, all five required (`userMessage` and `metadata` are never forwarded), in a data part of the same media type |

