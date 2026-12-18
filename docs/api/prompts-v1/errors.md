# Prompts: errors

Part of [prompts (v1)](../prompts-v1.md). Vectors: [`requests.json`](../examples/prompts/requests.json).

| Status and code | When |
|---|---|
| 400 `bad_request` | Not one JSON object of the route's members: unknown member, a member twice in any object, wrong type, `null`, lone surrogate, body over `MAX_REQUEST_BYTES`, `revision` not `^[1-9][0-9]{0,18}$`, `updatePrompt` changing only `revision`, a path id of the wrong form |
| 400 `bad_scope`, `bad_cursor` | `scope` not `all`, `mine` or `shared`; `cursor` not a prompt id |
| 400 `bad_name`, `bad_title`, `bad_description`, `bad_body`, `bad_reference`, `bad_variable`, `undeclared_variable`, `unused_variable`, `bad_audience` | A refused save, with `at` (and `offset` for a reference) |
| 401, 403 `no_access` | No sign-in; the roles grant nothing |
| 403 `forbidden` | A write with a non-empty resulting audience by a person without `prompts.share` |
| 404 | An id not the caller's or shared with them, or none; a write by a non-owner |
| 409 `name_taken`, `too_many_prompts` | The person has that name; holds `MAX_PROMPTS` |
| 409 `stale_revision` | `updatePrompt`, `deletePrompt` or `renderPrompt` naming a `revision` the prompt has moved past |
| 415 | Not exactly `application/json` (a `charset` parameter is allowed; case ignored) |
| 422 `invalid_answer` | The answer does not fit the variables; carries `question` (a variable's id or `"*"`) and `rule` |
| 422 `rendered_too_long` | The text would pass `MAX_RENDERED_BYTES` |
| 503 | The store cannot answer |

[Which error wins](error-order.md).
