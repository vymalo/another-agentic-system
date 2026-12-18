# Surfaces, aliases and rejections

The default and only surface is `ORCH_SURFACES=agui`: the AG-UI routes and the resource API. The four legacy routes (`POST /api/threads`, `POST /api/threads/{id}/messages`, `GET /api/threads/{id}/events` and `…/stream`) were deprecated on 2026-09-29 and removed on 2026-09-30. They answer 404 (`POST /api/threads` answers 405, because its path also serves the thread list). An `ORCH_SURFACES` that still names `chat-api` stops the process at startup with an error that points here ([`bin/orchestrator`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/bin/orchestrator/README.md#surfaces)).

To start a thread and send a message, `POST /agui/agents/{agentId}` with a thread id you mint; to read the log, `GET /agui/threads/{threadId}/connect`. `{agentId}` may be an alias of an agent (`aliases` of `GET /api/agents`, [ADR 0049](../../../architecture/09-architecture-decisions.md)). The run is about that agent and a new thread is created under its `id`. A thread made under the old name is continued (no 409).

All `/agui/*` routes sit behind the edge identity (`X-Auth-Request-Email`, fail closed), except `/agui/public/shared/…`. Every pre-stream rejection is an RFC 9457 `application/problem+json` response; nothing is streamed before the checks pass.
