# Projects (v1): Errors, and which wins, part 4

Part 4 of [Projects (v1): Errors, and which wins](errors-and-which-wins.md).

- `createProject`: **404** (workspace), the values in the order of [the fields](the-fields-of-a-project.md#the-fields-of-a-project), 422 `unknown_agent`, 422
  `unknown_model_server`; then, in the store, 409 `name_taken` and `too_many_projects`.
- `updateProject`, `archiveProject`: **404**, **403 `forbidden`**, **409 `project_archived`** (not for `archiveProject`, which is idempotent),
  **422 `fixed_member`**, **409 `stale_revision`**, then the values of the whole project as it would be, then the 422s, then 409 `name_taken`. A
  request that changes nothing writes nothing and keeps the revision (the revision is still checked).
- `getProject`: 404.

A write is one statement, so there is no half-saved project.

## What the server logs

A name, a description, instructions, a URL, a path and an email are **in no log line, trace or error text**: the request log holds the method and the
path (ids only), and a problem names positions and ids and never quotes a value. A project is in no thread, no fork and no export, and no event
records it.

Next: [The routes, in short](errors-and-which-wins-5.md).
