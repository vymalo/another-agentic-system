# Reading a shared thread

A thread its owner shared (ADR 0040) is read through its link by two routes. Each is the connect stream over the **reader projection** instead of the log.

- `GET /agui/shared/{token}/connect`: a signed-in person (any role that holds `thread.read`; the identity layer applies).
- `GET /agui/public/shared/{token}/connect`: **anybody**, outside the identity layer. No identity is asked for, an `Authorization` header is ignored, and the edge strips it.

`{token}` is the link's capability, not the thread's id. A thread's own `/agui/threads/{id}/connect` is still the owner's.

**Same as [connect](../connect/stream.md):** the request (`Last-Event-ID`, `?mode=run`, `Accept`) and the frames (`id:` on resume points). So are replay from the start or a cursor, following across runs, keepalive and the lifetime that ends the stream (ADR 0082). What the owner writes after sharing is shown too: a link is live, not a snapshot.

