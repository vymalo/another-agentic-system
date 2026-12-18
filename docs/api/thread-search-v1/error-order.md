# Thread search: which error wins

Part of [searching a person's own threads (v1)](../thread-search-v1.md).

When two errors apply, the first of this list wins:

1. 401
2. 429
3. 403
4. 415
5. the shape of the body (400 `bad_request`). That is a non-object, a member not allowed or twice, a wrong type, `null`, a lone surrogate, or a `limit` that is no integer literal
6. `q` (400 `query_empty`, then `query_too_long`)
7. the range of `limit`
8. `archived`, then `branches` (400 `bad_request`)
9. the cursor (400 `bad_cursor`)
10. the store (503)

So `{"q": "", "limit": "x"}` is `bad_request`, because the shape is read first. `{"q": " ", "limit": 0}` is `query_empty`. `{"q": "a", "cursor": "x"}` is `bad_cursor`, because a query with no term is still checked against the cursor. `requests.json` holds every one of these.

The query is never in a URL, because the route is a `POST` that writes nothing. A server's log lines hold the number of terms and nothing of the words.
