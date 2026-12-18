# A person's prompt library (v1): The variables, part 12

Part 12 of [A person's prompt library (v1): The variables](the-variables.md).

An **optional variable left unanswered** (`values: []`, no `other` or `text`) renders as the **empty string**: no line is removed and **the default is
never used**. There is **no second pass**: a value that holds `{{y}}` is written as it is. Nothing is trimmed. Before building anything, the server adds up the
sizes: if the text would be over `MAX_RENDERED_BYTES` it is **422 `rendered_too_long`** and nothing is built.

If the request holds a `revision` that is not the prompt's current one, it is **409 `stale_revision`**: the person filled in a form for a body that has
changed. Without one the current prompt is rendered, and the answer says which `revision` it used.

## Errors, and which wins

[Vectors: `requests.json`](../examples/prompts/requests.json)

Next: [part 13](the-variables-13.md).
