# Projects: errors

Part of [Projects (v1)](../projects-v1.md). Vectors: [`requests.json`](../examples/projects/requests.json).

| Status and code | When |
|---|---|
| 400 `bad_request` | Not one JSON object of the route's members: unknown or repeated member, wrong type, `null`, lone surrogate, body over `MAX_REQUEST_BYTES`, `revision` not `^[1-9][0-9]{0,18}$`, `updateProject` changing only `revision`, bad `home` or path id |
| 400 `bad_scope`, `bad_cursor` | `scope` not `all`, `mine` or `shared`; `cursor` not a project id |
| 400 `bad_name`, `bad_description`, `bad_repository`, `bad_instructions`, `bad_members`, `bad_tier`, `bad_model_servers`, `bad_cleanup` | A refused save, with `at` |
| 401, 403 `no_access` | No sign-in; the roles grant nothing |
| 403 `forbidden` | A write by a member who is not the owner |
| 404 | An id the caller neither owns nor is a member of, or none; a workspace the caller is not in |
| 409 `name_taken`, `too_many_projects` | Name in use in that workspace; owner holds `MAX_PROJECTS` |
| 409 `stale_revision`, `project_archived`, `project_fixed` | Changed since `revision`; write to (or chat in) an archived project; a thread with a project names another |
| 415 | Not exactly `application/json` (a `charset` parameter is allowed; case ignored) |
| 422 `fixed_member`, `local_project_members` | `home` or `workspaceId` sent to `updateProject` (`at` says which); members on a local project |
| 422 `unknown_agent`, `unknown_model_server`, `tier_above_project` | An id the caller may not use; a message above the ceiling |
| 503 | The store cannot answer |
