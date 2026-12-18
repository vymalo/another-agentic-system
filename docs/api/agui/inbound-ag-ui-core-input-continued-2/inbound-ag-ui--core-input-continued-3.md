# AG-UI binding: Inbound: AG-UI → core input (continued) (3 of 13)

[All parts](../inbound-ag-ui-core-input-continued-2.md)

| `RunAgentInput` / request | Core effect |
|---|---|
| Thread terminal (`idle`, `done`, `failed`, `cancelled`), one new user message | Served: `Input::UserMessage` starts the thread's next job ([ADR 0020](../../../architecture/09-architecture-decisions.md)): `user_message`, `job_started`, a delegation. The run is an ordinary run from `RUN_STARTED` on |
| Thread terminal, an A2UI action | 409, "this card belongs to a finished request" |
| `protocolVersion` of another major | 400 before the stream; a newer 1.x is served with a warning |
| `tools`, `context` | Ignored with a warning (open question 18) |
| `state` | Ignored (producer-owned) |
| `parentRunId` | Recorded in metadata, no effect |
| Non-text content parts | Skipped with a warning; the run does not fail |
