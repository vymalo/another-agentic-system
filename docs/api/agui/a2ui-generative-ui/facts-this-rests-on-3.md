# AG-UI binding: A2UI (generative UI) (5 of 14)

[All parts](../a2ui-generative-ui.md)

The AG-UI side (*verified 2026-09-29*): the ecosystem carries A2UI as `ACTIVITY_SNAPSHOT` with
`activityType: "a2ui-surface"`, `content.a2ui_operations` and `replace: true` (`@ag-ui/a2ui-middleware`);
a surface is keyed by the `surfaceId` inside the operations, not by `messageId`; an action returns as
`forwardedProps.a2uiAction.userAction`, whose members are all optional in the middleware's type
(`name`, `surfaceId`, `sourceComponentId`, `context`, `timestamp`). The middleware's own dialect is
`"v0.9"`, which the web lowers to: it is the client's business, never the orchestrator's.

*Unverified:* whether an A2A 1.0 agent puts the media type in `Part.mediaType` or in
`metadata.mimeType`. The A2UI pages predate A2A 1.0 and show `metadata`; so both are read and both
are written. Whether A2UI's SDKs read the `A2A-Extensions` header (the spec's examples write
`X-A2A-Extensions`) is unknown; both are sent, and adam-rs reads the card and the metadata, not the header.
