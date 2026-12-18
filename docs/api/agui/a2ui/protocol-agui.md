# A2UI on AG-UI

Continues [what A2UI v1.0 says](protocol.md).

Catalogs: basic `https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json`. A catalog is `{catalogId, protocolVersion, components, …}` with `protocolVersion` exactly `"1.0"`; a v0.9 catalog cannot be used by a v1.0 runtime.

**On AG-UI** (`@ag-ui/a2ui-middleware` 0.0.10) A2UI is an `ACTIVITY_SNAPSHOT` with `activityType: "a2ui-surface"`, `content.a2ui_operations` and `replace: true`. A surface is keyed by the `surfaceId` inside the operations, not by `messageId`. An action returns as `forwardedProps.a2uiAction.userAction`, whose members are all optional in the middleware's type. The middleware's own dialect is `"v0.9"`, which the web lowers to: never the orchestrator's business.

**Unverified:** whether an A2A 1.0 agent puts the media type in `Part.mediaType` or `metadata.mimeType` (both are read and written). It is also unverified whether A2UI's SDKs read `A2A-Extensions` (both headers are sent).
