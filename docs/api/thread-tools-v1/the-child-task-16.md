# A2A extension: thread tools (v1): The child task, part 16

Part 16 of [A2A extension: thread tools (v1): The child task](the-child-task.md).

- MCP tools: `structuredContent` should be accompanied by the same JSON as text; an unknown tool is a protocol error
  (`-32602`); a tool's own failure is a result with `isError: true` (MCP specification 2025-11-25, tools,
  <https://modelcontextprotocol.io/specification/2025-11-25/server/tools>).

*Verified 2026-10-01, by this repository's tests* (`crates/surface-thread-tools/tests/`, rmcp 3.5.0): the MCP server
library serves a stateless service on the exact parametrised path `/thread-tools/{threadId}/mcp` (it ignores the path
it is called at; the guard reads the thread from it); its Host check refuses a host that is not listed with `403`; with
the list of allowed origins empty, a request that carries an `Origin` header is refused with `403` (so the library's
check does cover `Origin`, as configured here); a request with no `Authorization` header, a bad token and a good token
for another thread are the two `401` answers above, through the library's own middleware order (the guard runs first).
