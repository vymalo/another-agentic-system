# AG-UI binding: Reading a shared thread (3 of 9)

[All parts](../reading-a-shared-thread.md)

- **Read-only.** The stream starts no run and takes no input; a run `POST` with the thread's id by anybody but the owner is the 404 it
  always was.

- **The stream ends** when the link is taken down, replaced by a new one (`POST …/share/rotate`), or narrowed below what the stream was
  opened for (`public` for the public route, `internal` for the signed-in one), at the deployment's lifetime like every stream
  (ADR 0082; a signed-in stream also at its token's expiry, and an hour at most either way). A reader whose stream ended at its
  lifetime reopens it with its last `id:`; one whose link was revoked gets the 404. The share is read again when a `thread_shared`
  or `thread_unshared` event passes, so a revocation ends a stream as soon as it is committed, and at least every 30 s whatever
  else happens (*unverified* under load; the number is the planner's); a store that cannot answer ends it too.

- **One 404** for every way a link can fail: an unknown or malformed token, a bad MAC, a private or revoked thread, a cap that was
  lowered, an `internal` link on the public route. The same body for each, before any stream byte.
