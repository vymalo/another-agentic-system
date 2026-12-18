# A person's prompt library (v1): The routes, in short, part 3

Part 3 of [A person's prompt library (v1): The routes, in short](the-routes-in-short.md).

| Method | Server call | Answers |
|---|---|---|
| `prompts/list` | `App::list_prompts(principal, all, …)` | every prompt the caller sees, in one page: `name`, `title`, `description`, and its variables as `arguments` |
| `prompts/get` | `App::get_prompt` then `App::render_prompt` | one message, role `user`, its text the rendered prompt; **nothing is sent and nothing is written** |

- **Name.** A prompt is listed under its own `name`. Two prompts the same person sees can hold one name (names are
  unique per owner, and a shared prompt is someone else's), and MCP addresses a prompt by name: when a name is not
  unique in the caller's list, **both** prompts are listed under their `id` (`p-…`) instead. A client does not try to
  parse a name; it gets one from `prompts/list` and gives it back to `prompts/get`.

Next: [part 4](the-routes-in-short-4.md).
