# A person's prompt library (v1): The variables, part 13

Part 13 of [A person's prompt library (v1): The variables](the-variables.md).

| | |
|---|---|
| 400 `bad_request` | the body is not one JSON object of the route's members (an unknown member, **a member twice in any object of the request, a variable's, an option's or an answer's included**, a member of the wrong type, `null` for any member, a lone surrogate, a body over `MAX_REQUEST_BYTES`, a `revision` that is not `^[1-9][0-9]{0,18}$`, `updatePrompt` with nothing to change besides `revision`), or a path id of the wrong form |
| 400 `bad_scope`, `bad_cursor` | `scope` is not `all`, `mine` or `shared`; `cursor` is not a prompt id |
| 400 `bad_name`, `bad_title`, `bad_description`, `bad_body`, `bad_reference`, `bad_variable`, `undeclared_variable`, `unused_variable`, `bad_audience` | a save the rules above refuse, with `at` (and `offset` for a reference) |
| 401, 403 `no_access` | no sign-in; the roles grant nothing |
| 403 `forbidden` | a write whose resulting audience is not empty, by a person without `prompts.share` |
| 404 | an id that is not the caller's and is not shared with them, or that does not exist; a write by a non-owner |
| 409 `name_taken` | the person already has a prompt of that name |

Next: [part 14](the-variables-14.md).
