# Shared streams: errors

| Status | When |
|---|---|
| 400 | `Last-Event-ID` is not a non-negative integer, or `mode` is not `run` |
| 401 | Signed-in route: no identity |
| 403 | Signed-in route: no role holds `thread.read`, or the roles grant nothing |
| 404 | **Every** link that does not work (one body) |
| 406 | `Accept` excludes `text/event-stream` |
| 429 | Public route: too many open streams for this link or in all |
