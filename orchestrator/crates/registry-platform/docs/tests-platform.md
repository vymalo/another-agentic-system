# `tests/platform.rs`

The platform client, over real HTTP:

- entries (endpoint, title, tags, origin, audience, agent token, no secret in any `Debug`)
- the request (`Accept`, bearer, no `Authorization` without a token).
- `max-age` serves without a request.
- `no-store` and no `max-age` ask every time.
- `ETag` and `304` (with the 304's `max-age`).
- a changed document.
- `Last-Modified`.
- the cap.
- a stale copy never served when the registry is down.
- 401, 403, 5xx, 404, 204, a redirect, a timeout, a closed port (no address in any text).
- unreadable documents and media-type parameters or case.
- an unasked 304.
- invalid items skipped.
- eight concurrent readers make one request and share a failure.
- a bad URL or token fails at build.
