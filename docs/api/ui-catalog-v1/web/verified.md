# What was verified (2026-10-01)

*Verified 2026-10-01* from the raw files of `github.com/google/A2UI` (`main`, `specification/v0_9_1/json/{client_capabilities,server_capabilities,server_to_client,client_to_server}.json`) and <https://a2ui.org/specification/v0.9.1-a2ui-extension-specification/>:

- Client capabilities have `supportedCatalogIds` (required array of strings) and `inlineCatalogs`, "should only be provided if the agent declares `acceptsInlineCatalogs: true`". A catalog is `{catalogId (required), components: {name: JSON Schema}, functions?, theme?}` with `additionalProperties: false`.
- The agent's side (server capabilities, and the card's `params`) is `{supportedCatalogIds?, acceptsInlineCatalogs?}`; `acceptsInlineCatalogs` defaults to `false`.
- `createSurface` requires `surfaceId` and `catalogId`. A client action is `{version, action: {name, surfaceId, sourceComponentId, timestamp, context}}`, all five required.
- Instances are `{"id", "component": "<Name>", …props}`; the basic catalog fixes the name with `properties.component.const`.
- **A discrepancy in A2UI's files:** the JSON schema keys capabilities by `"v0.9"`, the extension page's example by `"v0.9.1"`. The orchestrator sent `"v0.9.1"` (ADR 0013); adam-rs read both.
