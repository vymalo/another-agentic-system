# Projects: which error wins

Part of [errors](errors.md).

When two errors apply, the first wins. Every route: 401, 403 `no_access`, 415, then the shape (400 `bad_request`, `bad_scope`, `bad_cursor`). Then:

- `createProject`: 404 (workspace), the values in the order of [the fields](fields.md), 422 `unknown_agent`, 422 `unknown_model_server`; then, in the store, 409 `name_taken` and `too_many_projects`.
- `updateProject`, `archiveProject`: 404, 403 `forbidden`, then 409 `project_archived` (not for `archiveProject`, which is idempotent). Next come 422 `fixed_member` and 409 `stale_revision`. Then the values of the whole project as it would be, the 422s, and 409 `name_taken`. A request that changes nothing writes nothing and keeps the revision, which is still checked.
- `getProject`: 404.

A write is one statement, so no project is half saved.

**What the server logs.** A name, description, instructions, URL, path and email are in no log line, trace or error text. The request log holds the method and the path (ids only); a problem names positions and ids, never a value. A project is in no thread, fork or export, and no event records it.
