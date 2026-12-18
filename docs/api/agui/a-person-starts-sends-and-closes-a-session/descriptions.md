# AG-UI binding: A person starts, sends and closes a session (11 of 13)

[All parts](../a-person-starts-sends-and-closes-a-session.md)

## Descriptions

*Built 2026-10-02 ([ADR 0035](../../../architecture/09-architecture-decisions.md)).* A thread has no description until the orchestrator's own
model writes one when a job ends or pauses for the person, or a person writes one (`PATCH /api/threads/{threadId}` with
`description`, `patchThread` in the [contract](../../../../orchestrator/schema/chat.cstack)); a person can also clear it with an empty one. Every change is one
commit: the `thread_described{description, source}` event and the thread's stored description, so a listing that says the
description has the event in the log. AG-UI says it exactly as it says a [title](titles.md#titles), because the description is a member of
`snapshot.thread` and has no frame of its own:
