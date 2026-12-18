# Prompts: the same library as MCP prompts

Part of [prompts (v1)](../prompts-v1.md).

The orchestrator's MCP server (`/mcp`, [ADR 0019](../../architecture/09-architecture-decisions.md), `orchestrator/crates/surface-mcp`) serves the caller's library as MCP prompts, exactly what `listPrompts?scope=all` answers that person.

| Method | Server call | Answers |
|---|---|---|
| `prompts/list` | `App::list_prompts(principal, all, …)` | Every prompt the caller sees, in one page with no cursor: `name`, `title`, `description`, variables as `arguments`. Reading variables costs one store read per prompt that has any |
| `prompts/get` | `App::get_prompt`, then `App::render_prompt` | One `user` message holding the rendered text. Nothing is sent or written |

- **Name.** A prompt is listed under its `name`. Names are unique per owner, but a shared prompt is someone else's. So when a name is not unique in the caller's list, both prompts are listed under their `id` (`p-…`). A client gets a name from `prompts/list` and gives it back. It never parses one.
- **Arguments and errors:** [see below](mcp-arguments.md).
- It never creates, edits, deletes or shares a prompt, and `prompts/get` starts no job: the person sends the text.

[Connecting a client](mcp-client.md).
