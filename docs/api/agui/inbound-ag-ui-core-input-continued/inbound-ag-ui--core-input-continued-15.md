# AG-UI binding: Inbound: AG-UI → core input (continued) (15 of 15)

[All parts](../inbound-ag-ui-core-input-continued.md)

| `RunAgentInput` / request | Core effect |
|---|---|
| `forwardedProps.a2uiAction.userAction` (ADR 0013) | `Input::UiAction{surfaceId, name, sourceComponentId, context, version, runId}`; on a blocked thread it answers the interrupt, as a message does. `name`, `surfaceId` and `sourceComponentId` are required strings and `context` an object (default `{}`); `timestamp`, `userMessage` and `type` are dropped. The id must be one the thread has now: an A2UI surface, whose version is the surface's, or a trusted card (`trusted-<seq>`, ADR 0083), which has no surface and no dialect and is accepted as it is. See [Actions](../actions/a2ui-generative-ui-continued.md#actions) |
