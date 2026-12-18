# Prompts: MCP arguments and errors

Part of [the MCP prompts](mcp.md).

- **Arguments.** Each variable is one argument: `name` is the variable's `id`, `description` its `question`, `required` unless `"required": false`. An argument is a string. `text` and `longText` take it as the answer's `text`; `multiple`, `rank` and `select` with `multiple: true` read a trimmed comma-separated list. Other kinds take one value: a choice by its `value` (not label), a `scale` or `number` as digits. The prompt then renders under [the answer rules](answer.md).
- **Errors** are protocol errors:
  - `unknown prompt "<name>"`: another person's private prompt, one shared with other roles and one that never existed read the same.
  - `unknown argument "<name>"`.
  - For a refused answer, the variable's id and the rule (`the answer for "focus" breaks the rule "not_offered"`), never the value.
