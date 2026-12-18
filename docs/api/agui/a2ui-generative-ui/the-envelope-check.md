# AG-UI binding: A2UI (generative UI) (9 of 14)

[All parts](../a2ui-generative-ui.md)

### The envelope check

Every A2UI part passes it before anything is stored or shown; there is no path around it
(`orch_core::check_operations`, run by the A2A adapter on each part and again by `transition` on every
`AgentUpdate::Ui`, so an adapter that forgot cannot put an unchecked payload in the log). A part that fails becomes an `error` event (`retryable:false`, the rule
that broke, attributed to the agent) and **nothing of it is passed on**; the rest of the message, and
the turn, go on.

| Rule | Limit |
|---|---|
| The part is a data part whose `data` is a JSON array | not text, raw or a URL, even with the media type |
| Not empty; at most | 256 messages |
| Serialised size at most | 64 KiB (the renderer's per-surface limit, so a payload it would refuse is never stored) |
| Every message is an object with a string `version` | `"1.0"`; anything else — `"v0.9"`, `"v0.9.1"`, `"v1.0"` — is refused as an unknown version (ADR 0075) |
| Every message has exactly one operation | `createSurface`, `updateComponents`, `updateDataModel` or `deleteSurface`; `callRendererFunction` and `agentFunctionResponse` are not relayed |
| The operation body is an object with a `surfaceId` | 1 to 256 bytes |
