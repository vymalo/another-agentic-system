# Projects (v1): Errors, and which wins, part 3

Part 3 of [Projects (v1): Errors, and which wins](errors-and-which-wins.md).

| | |
|---|---|
| 409 `stale_revision` | `updateProject`, `archiveProject`: the project changed since the revision sent |
| 409 `project_archived` | a write to an archived project, or a chat that would start in one |
| 409 `project_fixed` | a run on a thread that has a project names another |
| 415 | the media type is not **exactly `application/json`** (a parameter such as `charset` is allowed, the case is ignored) |
| 422 `fixed_member` | `home` or `workspaceId` sent to `updateProject` (`at` says which) |
| 422 `local_project_members` | members on a local project |
| 422 `unknown_agent`, `unknown_model_server` | an id the caller may not use |
| 422 `tier_above_project` | a message above the project's tier ceiling |
| 503 | the store cannot answer |

**When two errors apply, the first of these wins.** For every route: 401, 403 `no_access`, then 415, then the shape (400 `bad_request`, `bad_scope`,
`bad_cursor`). Then:

Next: [part 4](errors-and-which-wins-4.md).
