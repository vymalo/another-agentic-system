# AG-UI binding: Reading a shared thread (4 of 9)

[All parts](../reading-a-shared-thread.md)

- **The public route is rate limited** per link and in all, and holds one of the link's **stream permits** while open (5 per link and
  50 in all by default, `sharing.rateLimit`): 429 with `Retry-After` and `code: too_many_streams` when they are taken.

- **Headers:** `Cache-Control: no-store, no-transform`, `X-Accel-Buffering: no`, `X-Robots-Tag: noindex, nofollow`.

- **A reader joining late** sees a reply that is still being written once it is committed to the log, not the text in flight (live
  text is relayed, not stored: [ADR 0027](../../../architecture/09-architecture-decisions.md)).

| Status | When |
|---|---|
| 400 | `Last-Event-ID` is not a non-negative integer, or `mode` is not `run` |
| 401 | Signed-in route: no identity |
| 403 | Signed-in route: no role of the caller holds `thread.read`, or their roles grant nothing |
| 404 | **Every** link that does not work (one body) |
| 406 | `Accept` excludes `text/event-stream` |
| 429 | Public route: too many open streams for this link or in all |
