# AG-UI routes and the contract

Part of the [AG-UI binding](../agui.md).

## Routes

| Operation | Route | Standard? |
|---|---|---|
| Run: create a thread, send a message, answer an interrupt, send an A2UI action | `POST /agui/agents/{agentId}` | Yes, HTTP + SSE |
| Attach, replay, follow, resume | `GET /agui/threads/{threadId}/connect` ([connect](connect-binding/connect-binding.md#connect-binding)) | Ours |
| A page of the replay, newest first, or a catch-up | `GET /agui/threads/{threadId}/history` ([history](../history.md)) | Ours |
| Capabilities | `GET /agui/agents/{agentId}/capabilities` | Shape standard |
| Follow a shared thread, signed in | `GET /agui/shared/{token}/connect` | Ours |
| Follow a public shared thread | `GET /agui/public/shared/{token}/connect` | Ours, outside identity |
| Agents, threads, export, cancel, health | `/api/*`, `/healthz`, `/readyz` | REST resource API |

`{agentId}` may be an alias (`aliases` of `GET /api/agents`, [ADR 0049](../../architecture/09-architecture-decisions.md)): a new thread goes under the agent's `id`.

All `/agui/*` routes sit behind the edge identity (`X-Auth-Request-Email`, fail closed), except `/agui/public/shared/…` ([shared threads](reading-a-shared-thread/reading-a-shared-thread.md#reading-a-shared-thread)). Every rejection before the stream is an RFC 9457 `application/problem+json`; nothing streams before the checks pass.

The legacy chat operations are gone (404, or 405 for `POST /api/threads`). `ORCH_SURFACES=agui` is the only surface; naming `chat-api` stops the process.
