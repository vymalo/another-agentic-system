# A person's prompt library (v1): The routes, in short

This page is part of [A person's prompt library (v1)](../prompts-v1.md).

## The routes, in short

| Route | Success | Notes |
|---|---|---|
| `GET /api/prompts?scope=all\|mine\|shared&cursor=p-...` | 200 `{limit, held, items, nextCursor?}` | up to `PAGE` summaries ordered by `id` (bytewise); `held` is how many the caller owns, for any scope; `items` have no `body` and no `variables`, and have `variableCount`; `audience` only on the caller's own; `all` is the caller's own and the ones shared with them, `shared` leaves the caller's own out |
| `POST /api/prompts` | 201 `Prompt` | |
| `GET /api/prompts/{promptId}` | 200 `Prompt` | own, or shared with the caller |
| `PATCH /api/prompts/{promptId}` | 200 `Prompt` | `{revision (required), name?, title?, description?, body?, variables?, audience?}`; a member given **replaces** the whole member |
| `DELETE /api/prompts/{promptId}?revision=N` | 204 | `revision` is optional |
| `POST /api/prompts/{promptId}/render` | 200 `{text, revision}` | `{revision?, answers}` |

A **`Prompt`** is `{id, name, title, description, body, variables, own, audience?, revision, updatedAt}`; `revision` is a string; `audience` is there
only when `own`. **Every answer under `/api/prompts` carries `Cache-Control: no-store`**, the 401, the 403 `no_access`, a 404 or 405 for a path or a verb the routes do not
have, the 415 and a timeout's 503 included.

## The same library as MCP prompts

The orchestrator's MCP server (`/mcp`, [ADR 0019](../../architecture/09-architecture-decisions.md),
`orchestrator/crates/surface-mcp`) serves the caller's library as **MCP prompts**: an MCP client that knows the library
needs no route of its own. The server enables `prompts` in its capabilities, and the library it lists is the caller's
principal's, exactly what `listPrompts?scope=all` answers that person.

| Method | Server call | Answers |
|---|---|---|
| `prompts/list` | `App::list_prompts(principal, all, …)` | every prompt the caller sees, in one page: `name`, `title`, `description`, and its variables as `arguments` |
| `prompts/get` | `App::get_prompt` then `App::render_prompt` | one message, role `user`, its text the rendered prompt; **nothing is sent and nothing is written** |

- **Name.** A prompt is listed under its own `name`. Two prompts the same person sees can hold one name (names are
  unique per owner, and a shared prompt is someone else's), and MCP addresses a prompt by name: when a name is not
  unique in the caller's list, **both** prompts are listed under their `id` (`p-…`) instead. A client does not try to
  parse a name; it gets one from `prompts/list` and gives it back to `prompts/get`.
- **Arguments.** Each variable is one argument: its `name` is the variable's `id` (the `{{reference}}` of the body), its
  `description` is the `question`, and it is `required` unless the variable has `"required": false`. An argument is a
  **string**, because that is what MCP carries: a `text` or `longText` variable takes it as the `text` of the answer; a
  kind that takes several (`multiple`, `rank`, and a `select` with `"multiple": true`) reads it as a comma-separated
  list, trimmed; every other kind takes one value — a choice by its `value` (not its label) and a `scale` or `number` as
  its digits. The server then renders the prompt with [the answer rules of this page](the-variables.md#the-answer), so a choice is
  rendered as its label, a text as sent, and so on.
- **One page.** `prompts/list` answers every prompt the caller sees in a single page and sends no cursor (an MCP client
  asks for no more); reading a prompt's variables costs one store read per prompt that has any.
- **Errors**, as protocol errors (an MCP prompt call has no tool-level refusal): `unknown prompt "<name>"` for a name
  the caller's library does not hold — another person's private prompt, one shared with roles the caller does not have,
  and one that never existed are the same answer; `unknown argument "<name>"` for an argument that names no variable;
  and, for an answer the rules refuse, the variable's id and the rule (`the answer for "focus" breaks the rule
  "not_offered"`), never the value.
- **What it does not do.** No stage of it creates, edits, deletes or shares a prompt, and no `prompts/get` starts a job:
  the text goes to the client's message box and the person sends it, as on `/prompts`.

A client is configured like any MCP server of the deployment: the streamable HTTP transport at `https://<host>/mcp`
with `Authorization: Bearer <token>`, the token of an entry of `MCP_TOKENS_FILE` whose `user` is the person whose library
is wanted. The tool and prompt set is the server's, so the same connection gives `start_job` and the library.
*Unverified* (2026-11-24): each client's own configuration syntax — Claude Code's `claude mcp add --transport http …`
and OpenCode's `"mcp": {"<name>": {"type": "remote", "url": …, "headers": {…}}}` — is from that client's documentation
and was not run against this server.

## Limitations (what this is not)

- **No attachments, no files and no pictures in a prompt**, and no `images` question.
- **No folders, tags, search or ordering by the person** in this version: the list is by id and a client sorts it.
- **No history of a prompt's earlier revisions**, and no copy of a shared prompt into one's own library (a client reads the shared prompt and creates its
  own from what it read).
- **No per-person rate limit** on render in this version.
- **Unicode.** The control-character classes and the bidirectional ones are those of the code points named above; nothing else of Unicode's tables is read
  (no normalisation, no check for look-alike characters, no check of a script's mixture): a shared title can still be misleading, which is why a client
  draws it as plain text and names who may read it.
- **A save rule that is tightened later** is a change of what a stored row may hold: it needs a migration of the stored rows, or a reader that reads
  leniently. A store reads a row back through the same rules ([ADR 0070](../../architecture/09-architecture-decisions.md), *what the build settled*).

## API gaps found

None new. This page closes one gap of [ADR 0067](../../architecture/09-architecture-decisions.md): `deletePrompt`
takes an optional `revision`. `deleteUserToolServer` takes one too since 2026-12-12
([`userToolServers`](../config/usertoolservers/every-key-continued.md#usertoolservers)).
