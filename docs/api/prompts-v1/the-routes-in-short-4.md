# A person's prompt library (v1): The routes, in short, part 4

Part 4 of [A person's prompt library (v1): The routes, in short](the-routes-in-short.md).

- **Arguments.** Each variable is one argument: its `name` is the variable's `id` (the `{{reference}}` of the body), its
  `description` is the `question`, and it is `required` unless the variable has `"required": false`. An argument is a
  **string**, because that is what MCP carries: a `text` or `longText` variable takes it as the `text` of the answer; a
  kind that takes several (`multiple`, `rank`, and a `select` with `"multiple": true`) reads it as a comma-separated
  list, trimmed; every other kind takes one value — a choice by its `value` (not its label) and a `scale` or `number` as
  its digits. The server then renders the prompt with [the answer rules of this page](the-variables-7.md#the-answer), so a choice is
  rendered as its label, a text as sent, and so on.
- **One page.** `prompts/list` answers every prompt the caller sees in a single page and sends no cursor (an MCP client
  asks for no more); reading a prompt's variables costs one store read per prompt that has any.

Next: [part 5](the-routes-in-short-5.md).
