# AG-UI binding: Inbound: AG-UI → core input (continued) (1 of 15)

[All parts](../inbound-ag-ui-core-input-continued.md)

## Inbound: AG-UI → core input (continued)

| `RunAgentInput` / request | Core effect |
|---|---|
| Unknown `agentId` in the URL | 404 before the stream |
| Unknown `threadId` (a UUID), one new user message | Create the thread, owned by the edge identity, targeting the URL's `agentId` and the release in `forwardedProps["https://agents.vymalo.com/a2a/extensions/release-channels/v1"].release` (validated against the live card, fail closed, ADR 0008); then `Input::UserMessage{text}` with `messageId` and `runId` recorded |
| `threadId` owned by someone else, or colliding with another owner's thread | 404 before the stream, whatever the caller's roles: nobody reads another person's thread, an administrator included ([ADR 0039](../../../architecture/09-architecture-decisions.md), which reverses what [ADR 0033](../../../architecture/09-architecture-decisions.md) said of administrators) |
| Known `threadId`, URL `agentId` is not the thread's target | 409 before the stream |
| Known `threadId`, exactly one user message id not in the log, text content | `Input::UserMessage` |
| Several new messages, or a new non-user message | 422 before the stream (the orchestrator owns the history) |
