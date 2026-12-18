# Projects (v1): Errors, and which wins, part 2

Part 2 of [Projects (v1): Errors, and which wins](errors-and-which-wins.md).

| | |
|---|---|
| 400 `bad_request` | the body is not one JSON object of the route's members (an unknown member, a member twice in any object, a member of the wrong type, `null` for any member, a lone surrogate, a body over `MAX_REQUEST_BYTES`, a `revision` that is not `^[1-9][0-9]{0,18}$`, `updateProject` with nothing to change besides `revision`), a `home` that is not `cloud` or `local`, or a path id of the wrong form |
| 400 `bad_scope`, `bad_cursor` | `scope` is not `all`, `mine` or `shared`; `cursor` is not a project id |
| 400 `bad_name`, `bad_description`, `bad_repository`, `bad_instructions`, `bad_members`, `bad_tier`, `bad_model_servers`, `bad_cleanup` | a save the rules above refuse, with `at` |
| 401, 403 `no_access` | no sign-in; the roles grant nothing |
| 403 `forbidden` | a write by a member who is not the owner |
| 404 | an id that is not the caller's and is not one they are a member of, or that does not exist; a workspace the caller is not in |
| 409 `name_taken` | the owner has a project of that name in that workspace |
| 409 `too_many_projects` | the owner holds `MAX_PROJECTS` |

Next: [part 3](errors-and-which-wins-3.md).
