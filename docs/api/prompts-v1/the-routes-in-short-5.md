# A person's prompt library (v1): The routes, in short, part 5

Part 5 of [A person's prompt library (v1): The routes, in short](the-routes-in-short.md).

- **Errors**, as protocol errors (an MCP prompt call has no tool-level refusal): `unknown prompt "<name>"` for a name
  the caller's library does not hold — another person's private prompt, one shared with roles the caller does not have,
  and one that never existed are the same answer; `unknown argument "<name>"` for an argument that names no variable;
  and, for an answer the rules refuse, the variable's id and the rule (`the answer for "focus" breaks the rule
  "not_offered"`), never the value.
- **What it does not do.** No stage of it creates, edits, deletes or shares a prompt, and no `prompts/get` starts a job:
  the text goes to the client's message box and the person sends it, as on `/prompts`.

Next: [part 6](the-routes-in-short-6.md).
