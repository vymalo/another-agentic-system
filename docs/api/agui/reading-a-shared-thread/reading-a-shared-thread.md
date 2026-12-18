# AG-UI binding: Reading a shared thread (1 of 9)

[All parts](../reading-a-shared-thread.md)

## Reading a shared thread

A thread its owner shared ([ADR 0040](../../../architecture/09-architecture-decisions.md)) is read through its link by two routes
that are the connect stream over the **reader projection** instead of the log: `GET /agui/shared/{token}/connect` for a signed-in
person (any role that holds `thread.read`; the identity layer applies) and `GET /agui/public/shared/{token}/connect` for **anybody**
(outside the identity layer: no identity is asked for, an `Authorization` header is ignored, and the edge strips it). `{token}` is the
link's capability, not the thread's id; a thread's own `/agui/threads/{id}/connect` is still the owner's.

**What is the same as the connect binding:** the request (`Last-Event-ID`, `?mode=run`, `Accept`), the frames (the same
projection, `id:` on resume points), the replay from the start or a cursor, the follow across runs, keepalive comments, and the
lifetime that ends the stream (ADR 0082). What the owner writes after sharing is shown too (a link is live, not a snapshot).

**What is different:**
