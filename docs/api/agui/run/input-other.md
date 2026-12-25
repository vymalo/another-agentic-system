# Run input: members the core ignores

| `RunAgentInput` member | Core effect |
|---|---|
| `protocolVersion` of another major | 400; a newer 1.x is served with a warning |
| `tools`, `context` | Ignored with a warning |
| `state` | Ignored: producer-owned |
| `parentRunId` | Recorded in metadata, no effect |
| Non-text content parts | Skipped with a warning; the run does not fail |
| `forwardedProps.a2uiAction.userAction` (ADR 0013) | `Input::UiAction{surfaceId, name, sourceComponentId, context, version, runId}`; on a blocked thread it answers the interrupt, as a message does. `name`, `surfaceId` and `sourceComponentId` are required strings and `context` an object (default `{}`); `timestamp`, `userMessage` and `type` are dropped. The id must be one the thread has now: an A2UI surface, whose version is the surface's, or a trusted card (`trusted-<seq>`, ADR 0083), accepted as it is |
| Any `forwardedProps` key `vymalo.*` | [Run input keys](../props.md) |

With no message to carry it (an action, a cancel, an attach), a member is checked for its shape and then ignored with a warning. This holds for `vymalo.mentions`, `vymalo.tier`, `vymalo.networkTier` and `vymalo.locale`.
