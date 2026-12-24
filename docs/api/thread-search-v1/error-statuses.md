# Thread search: error statuses

Part of [searching a person's own threads (v1)](../thread-search-v1.md).

| Part | Rule |
|---|---|
| 401, 403 | no sign-in; no `thread.read` |
| 415 | The media type is not exactly `application/json`. Parameters such as `charset=utf-8` are allowed and case is ignored. `application/problem+json`, `application/json-seq` and no `Content-Type` are 415. |
| 429 `rate_limited` | A person searches in bursts, then a few times a second, counted apart for this route and for MCP. `Retry-After` is in seconds. |
| 503 `search_unavailable` | The store is down, the search took over 2 seconds (one budget for all its statements), or this process already runs 8 searches, those over MCP included (it answers at once and does not queue). `Retry-After` is in seconds. |
