# Endpoints

| Operation | Route | Standard? |
|---|---|---|
| Run (create a thread, send a message, answer an interrupt, send an A2UI action) | `POST /agui/agents/{agentId}` | Yes: HTTP + SSE binding |
| Attach, replay, follow across runs, resume | `GET /agui/threads/{threadId}/connect` | No: [connect binding](../connect-binding/connect-binding.md#connect-binding) |
| Read a **page** of the replay, newest turns first, or a catch-up | `GET /agui/threads/{threadId}/history` (and two shared variants) | No: [history](../../history.md), [ADR 0059](../../../architecture/09-architecture-decisions.md) |
| Capabilities | `GET /agui/agents/{agentId}/capabilities` | Shape standard, retrieval ours |
| Follow a **shared** thread, read-only, signed in | `GET /agui/shared/{token}/connect` | No: [reading a shared thread](../reading-a-shared-thread/reading-a-shared-thread.md#reading-a-shared-thread), [ADR 0040](../../../architecture/09-architecture-decisions.md) |
| Follow a **public** shared thread | `GET /agui/public/shared/{token}/connect` | No: outside the identity layer |
| Agents, threads, details, export, cancel, health | `/api/agents`, `/api/threads`, `/api/threads/{id}`, `/export`, `/cancel`, `/healthz`, `/readyz` | REST resource API |
