# A person's prompt library (v1): The variables, part 15

Part 15 of [A person's prompt library (v1): The variables](the-variables.md).

- `createPrompt`: **403 `forbidden`**, then the values in the order `name`, `title`, `description`, `body` (its size and characters), the references'
  grammar, the variables (each in order), `undeclared_variable`, `unused_variable`, `audience`; then, in the store, 409 `name_taken` and then
  `too_many_prompts`.
- `updatePrompt`: **404**, then **403 `forbidden`** (judged on the resulting audience), then **409 `stale_revision`**, then the values of the whole prompt as
  it would be (the same order), then 409 `name_taken`. A request that changes nothing writes nothing and keeps the revision (the revision is still
  checked).
- `deletePrompt`: 404, then 409 `stale_revision`. `renderPrompt`: the shape of the body (400), 404, 409 `stale_revision`, then 422.

A **write is one statement**, so there is no half-saved prompt. A revision is a string of decimal digits; it grows with every write across all
prompts, and **no revision is given twice**.

Next: [What the server logs](the-variables-16.md).
