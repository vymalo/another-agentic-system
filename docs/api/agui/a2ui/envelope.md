# The envelope check

Every A2UI part passes it before anything is stored or shown. `orch_core::check_operations` runs in the A2A adapter on each part and again in `transition` on every `AgentUpdate::Ui`, so an unchecked payload cannot reach the log.

A failing part becomes an `error` event (`retryable:false`, the broken rule, attributed to the agent) and **none of it is passed on**; the rest of the message and the turn go on.

| Rule | Limit |
|---|---|
| The part is a data part whose `data` is a JSON array | not text, raw or a URL, even with the media type |
| Not empty; at most | 256 messages |
| Serialised size at most | 64 KiB (the renderer's per-surface limit) |
| Every message is an object with a string `version` | `"1.0"`. Anything else (`"v0.9"`, `"v0.9.1"`, `"v1.0"`) is an unknown version (ADR 0075) |
| Every message has exactly one operation | `createSurface`, `updateComponents`, `updateDataModel` or `deleteSurface`. `callRendererFunction` and `agentFunctionResponse` are not relayed |
| The operation body is an object with a `surfaceId` | 1 to 256 bytes |

Components are **not** validated against a catalog here: the renderer refuses what it does not know. The error names the rule and quotes at most 32 characters of what the agent sent.

**Replays are safe:** a part's idempotency key is its place (`a2a:<task>:artifact:<id>:ui:<part>`, `a2a:msg:<id>:ui:<part>`, `a2a:<task>:status-msg:<id>:ui:<part>`). A surface that accompanies `input-required` is recorded **before** the status, inside the run the question ends.
