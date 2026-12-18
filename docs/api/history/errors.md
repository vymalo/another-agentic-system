# Thread history: errors and configuration

Part of [thread history pages](../history.md).

| Status | When |
|---|---|
| 400 | `before`, `since` or `after` is not an integer of 1 or more, `limit` is outside `1..=maxTurns`, or parameters that exclude each other are given |
| 401 | no identity (owner and signed-in routes) |
| 403 | no role of the caller holds `thread.read`, or their roles grant nothing |
| 404 | the thread or the link does not work for the caller (one answer, one body) |
| 406 | `Accept` excludes `application/json` |
| 429 | public route: too many requests for the link or for all links (`Retry-After`), or the link's stream permits are taken (`code: too_many_streams`) |
| 503 | the store is unavailable (`Retry-After`) |

The public route holds one of the link's stream permits while it folds, as an open connect does. The default is 5 per link and 50 in all. A request there costs one limiter token and a full fold, and the permit bounds how many folds run at once. A 404 costs the shared bucket more, as for every public route.

[Configuration](configuration.md).
