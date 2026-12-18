# Parts of a message and the agents' listener

## Parts of a message

`AppError::Attachment(AttachmentRefusal::PartsOff)` is a `422` with code `parts_unavailable`, no `Retry-After`, until `chat.parts` is on ([`message-parts-v1.md`](../../../../docs/api/message-parts-v1.md)). `GET /api/agents` lists `inputModes` for an agent whose card lists `file-refs/v1`. Mapping: `src/problem.rs`.

## The agents' listener

`agent_router(surfaces)` builds the router of `server.agentListener` ([ADR 0122](../../../../docs/architecture/09-architecture-decisions.md)). It serves the surfaces' machine routes at the root and nothing else, with the body limit, tracing and request ids. It has no identity layer, so a stamp or identity header sent there is never read; each surface's own guard is the only check. Every other path is the `404` problem. Test: `tests/agent_router.rs`.
