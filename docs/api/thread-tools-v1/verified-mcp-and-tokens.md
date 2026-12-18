# Thread tools: verified, tokens and MCP transport

Part of [thread tools (v1)](../thread-tools-v1.md).

**Verified 2026-10-01:**

- HS256 needs a key "of the same size as the hash output ... or larger", hence 32 bytes (RFC 7518 §3.2).
- A bearer token "expired, revoked, malformed, or invalid for other reasons" is `401` with error `invalid_token`; a request that "lacks any authentication information" gets no error code (RFC 6750 §3.1).
- `jti` "provides a unique identifier for the JWT" (RFC 7519 §4.1.7): a message id, one token per message, serves.
- MCP streamable HTTP: a server "MAY assign a session ID", so a stateless server is allowed, and servers "MUST validate the Origin header" (MCP specification 2025-11-25, transports). `THREAD_TOOLS_ALLOWED_HOSTS` is the orchestrator's reading of that rule for agent-to-server calls.
- MCP tools: `structuredContent` should come with the same JSON as text; an unknown tool is protocol error `-32602`. A tool's own failure is a result with `isError: true` (specification 2025-11-25, tools).

**Verified by this repository's tests** (`crates/surface-thread-tools/tests/`, rmcp 3.5.0): the MCP server library serves a stateless service on the parametrised path `/thread-tools/{threadId}/mcp` (the guard reads the thread from it); its Host check refuses an unlisted host with `403`; with the allowed-origins list empty, a request with an `Origin` header is `403`; no `Authorization` header, a bad token and a good token for another thread give the two `401` answers above, through the library's middleware order (the guard first).
