# A person's prompt library (v1): The routes, in short, part 2

Part 2 of [A person's prompt library (v1): The routes, in short](the-routes-in-short.md).

A **`Prompt`** is `{id, name, title, description, body, variables, own, audience?, revision, updatedAt}`; `revision` is a string; `audience` is there
only when `own`. **Every answer under `/api/prompts` carries `Cache-Control: no-store`**, the 401, the 403 `no_access`, a 404 or 405 for a path or a verb the routes do not
have, the 415 and a timeout's 503 included.

## The same library as MCP prompts

The orchestrator's MCP server (`/mcp`, [ADR 0019](../../architecture/09-architecture-decisions.md),
`orchestrator/crates/surface-mcp`) serves the caller's library as **MCP prompts**: an MCP client that knows the library
needs no route of its own. The server enables `prompts` in its capabilities, and the library it lists is the caller's
principal's, exactly what `listPrompts?scope=all` answers that person.

Next: [part 3](the-routes-in-short-3.md).
