# Run input: messages and threads

What the core does with a `RunAgentInput`.

| Input | Core effect |
|---|---|
| Unknown `agentId` in the URL | 404 |
| Unknown `threadId` (a UUID), one new user message | Creates the thread, owned by the edge identity, targeting the URL's `agentId` and the release in `forwardedProps["https://agents.vymalo.com/a2a/extensions/release-channels/v1"].release` (validated against the live card, fail closed). Then `Input::UserMessage{text}`, `messageId` and `runId` recorded |
| `threadId` owned by someone else, or colliding with another owner's | 404, whatever the caller's roles: nobody reads another person's thread, an administrator included |
| Known `threadId`, URL `agentId` is not the thread's target | 409 |
| Known `threadId`, exactly one user message id not in the log, text content | `Input::UserMessage` |
| Several new messages, or a new non-user message | 422: the orchestrator owns the history |
| Message ids already in the log, same words | Ignored (reconciliation by id), so a client may re-send the whole transcript. |
| Message id held, **other** words | 422 `message_id_reused`, before anything is written. |
| New user message on a blocked thread, no `resume` | Accepted as the answer |
| Thread terminal (`idle`, `done`, `failed`, `cancelled`), one new user message | Served: `Input::UserMessage` starts the next job (ADR 0020): `user_message`, `job_started`, a delegation, as an ordinary run |
| A run already open | 409, unless the run carries one new user message and `vymalo.send` ([sending while an agent works](send-while-working.md)) |
