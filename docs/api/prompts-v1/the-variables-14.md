# A person's prompt library (v1): The variables, part 14

Part 14 of [A person's prompt library (v1): The variables](the-variables.md).

| | |
|---|---|
| 409 `too_many_prompts` | the person holds `MAX_PROMPTS` |
| 409 `stale_revision` | `updatePrompt`, `deletePrompt` (when it names a `revision`) and `renderPrompt` (when it names one): the prompt has changed since |
| 415 | the media type is not **exactly `application/json`** (a parameter such as `charset` is allowed, the case is ignored) |
| 422 `invalid_answer` | the answer does not fit the variables; the members `question` (a variable's id, or `"*"`) and `rule` |
| 422 `rendered_too_long` | the text would be over `MAX_RENDERED_BYTES` |
| 503 | the store cannot answer |

**When two errors apply, the first of these wins.** For every route: 401, 403 `no_access`, then 415, then the shape of the request (400 `bad_request`,
`bad_scope`, `bad_cursor`; a path id of the wrong form). Then:

Next: [part 15](the-variables-15.md).
