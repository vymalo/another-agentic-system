# A2A extension: thread tools (v1): Verified and unverified (2026-10-02), part 2

Part 2 of [A2A extension: thread tools (v1): Verified and unverified (2026-10-02)](verified-and-unverified-2026-10-02.md).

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

Next: [part 3](verified-and-unverified-2026-10-02-3.md).
