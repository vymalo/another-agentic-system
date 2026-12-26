# Memory: the routes

Part of [A person's memory (v1)](../memory-v1.md). Each procedure stands for one route (ADR 0133).

| Procedure | Route | What |
|---|---|---|
| `listMyMemories` | `GET /api/me/memories?limit=&offset=` | The person's notes, newest first, paged. |
| `createMyMemory` | `POST /api/me/memories` | Write a note (`{text}`), by `person`. |
| `editMyMemory` | `PATCH /api/me/memories/{memoryId}` | Replace the words of one note. |
| `deleteMyMemory` | `DELETE /api/me/memories/{memoryId}` | Delete one, idempotent. |
| `getMyMemorySettings` | `GET /api/me/memory-settings` | The grants per agent, and the default. |
| `putMyMemorySettings` | `PUT /api/me/memory-settings` | Change one agent's `read` and `write`: `{agent, read, write}`. |
| `putThreadMemory` | `PUT /api/threads/{threadId}/memory` | Turn one thread's switch: `{on}`, answered as it is after. |

The calls for [what agents learned](lessons.md) and [where they learn](learning.md) are on their own pages.

The switch changes a thread, so it takes `thread.write` and the thread's owner. The others need no permission: they are the person's own data ([ADR 0039](../../architecture/09-architecture-decisions.md)), as `/api/me/prompts`. The owner is the signed-in caller, never a request member.

These choices fill what the contract left silent. They are drafts for the owner to reconcile with the ADR:

- the edit route, and paging by `limit` and `offset` with `nextOffset`;
- the codes `memory_disabled`, `memory_unavailable` and `too_many_agents`;
- the `memory` section;
- `MAX_MEMORY_AGENTS` 100 and a 128-byte agent id;
- `agents` as an object by agent id in the settings answer;
- `putThreadMemory` itself, `memory` on a thread and `conversationId` on a note.
