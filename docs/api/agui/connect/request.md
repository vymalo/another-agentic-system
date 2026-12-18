# Connect request and refusals

`GET /agui/threads/{threadId}/connect`, `Accept: text/event-stream` (or none, `*/*`, `text/*`).

| Input | Meaning |
|---|---|
| `Last-Event-ID` header | Resume after this seq: the `id:` of the last frame the client holds. Absent or empty: replay the whole thread |
| `?mode=run` | Close after the active run's terminal event, or right after the replay when no run is open. Default: follow across runs until the deployment's lifetime ends the stream (ADR 0082). Any other `mode` is 400 |

A cursor beyond the thread's last seq (stale or forged) counts as the last seq: the client waits for new events.

## Errors before the stream

Each is an RFC 9457 problem; nothing was streamed.

| Status | When |
|---|---|
| 400 | `Last-Event-ID` is not a non-negative integer; `mode` is not `run` |
| 401 | No edge identity |
| 403 | The caller's roles lack `thread.read` (`code: forbidden`), or grant nothing (`code: no_access`) |
| 404 | The thread does not exist for the caller: it is missing, its id is not a UUID, or it is someone else's, whatever the caller's roles (ADR 0039). One answer for all three; nothing names the thread or its owner |
| 406 | `Accept` excludes `text/event-stream` |
| 503 | The store is unavailable (`Retry-After`) |
