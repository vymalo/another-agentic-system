# Shared streams: how they end

- **Read-only.** The stream starts no run and takes no input.
- **The stream ends** when the link is taken down, replaced by a new one (`POST …/share/rotate`), or narrowed below what the stream was opened for (`public` for the public route, `internal` for the signed-in one). It also ends at the deployment's lifetime like every stream (ADR 0082; a signed-in stream also at its token's expiry; an hour at most). A reader whose stream ended at its lifetime reopens it with its last `id:`; one whose link was revoked gets the 404.
- The share is read again when a `thread_shared` or `thread_unshared` event passes, so a revocation ends a stream as soon as it is committed, and at least every 30 s whatever else happens. A store that cannot answer ends it too.
- **One 404** for every way a link can fail: an unknown or malformed token, a bad MAC, a private or revoked thread, a lowered cap, an `internal` link on the public route. The same body for each, before any stream byte.
- **The public route is rate limited** per link and in all, and holds one of the link's **stream permits** while open (5 per link and 50 in all by default, `sharing.rateLimit`): 429 with `Retry-After` and `code: too_many_streams` when they are taken.
- **Headers:** `Cache-Control: no-store, no-transform`, `X-Accel-Buffering: no`, `X-Robots-Tag: noindex, nofollow`.
- A reader joining late sees a reply still being written once it is committed: live text is relayed, not stored.

