# A2A extension: thread tools (v1): Verified and unverified (2026-10-02)

This page is part of [A2A extension: thread tools (v1)](../thread-tools-v1.md).

## Verified and unverified (2026-10-02)

*Verified 2026-10-02* (MCP specification 2025-11-25, <https://modelcontextprotocol.io/specification/2025-11-25/basic>,
"General fields"):

- `_meta` "is reserved by MCP to allow clients and servers to attach additional metadata to their interactions". A key has
  an optional **prefix**, "a series of labels separated by dots (`.`), followed by a slash (`/`)", and a **name** that
  begins and ends with an alphanumeric character and may hold hyphens, underscores and dots. A prefix whose second label is
  `modelcontextprotocol` or `mcp` is reserved. So `thread-tools/v1` is a valid key and the URI of the extension is not.
- A tool definition may carry `icons` whose `src` is an HTTP(S) URL or a base64 `data:` URI, and consumers "MUST" treat
  icon bytes as untrusted, fetch without credentials and keep a strict allow-list of image types; a client that renders
  icons must support PNG and JPEG and should support SVG and WebP (MCP specification 2025-11-25, "icons"). The relay uses
  only a configured `data:` icon.
- Tool names "SHOULD" be 1 to 128 characters of letters, digits, `_`, `-` and `.`
  (<https://modelcontextprotocol.io/specification/2025-11-25/server/tools>); the relay's names are stricter (64
  characters, no dot).
- An unknown tool is a protocol error (`-32602`) and a tool's own failure is a result with `isError: true`; clients
  "SHOULD" give tool execution errors to the model, and "MAY" give protocol errors (same page).

*Unverified:* that 64 characters is the limit of every model API an agent here uses; that an `ask_agent` call of half an
hour survives every proxy between an agent and the endpoint (the heartbeat every 30 seconds is the mitigation, and the
agent re-attaches by its `callId`).
