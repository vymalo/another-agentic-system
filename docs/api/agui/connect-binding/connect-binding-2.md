# AG-UI binding: Connect binding (2 of 10)

[All parts](../connect-binding.md)

| Status | When |
|---|---|
| 400 | `Last-Event-ID` is not a non-negative integer; `mode` is not `run` |
| 401 | No edge identity |
| 403 | The caller's roles lack `thread.read` (`code: forbidden`), or grant nothing (`code: no_access`) |
| 404 | The thread does not exist for the caller: it is missing, its id is not a UUID, or it is someone else's (whatever the caller's roles, [ADR 0039](../../../architecture/09-architecture-decisions.md)). One answer for all three; nothing in it names the thread or its owner. |
| 406 | `Accept` excludes `text/event-stream` |
| 503 | The store is unavailable (`Retry-After`) |

A cursor beyond the thread's last seq (stale or forged) counts as the last seq: the client waits
for new events.

**Response.** `200 text/event-stream`:
