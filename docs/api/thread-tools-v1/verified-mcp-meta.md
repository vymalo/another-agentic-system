# Thread tools: verified, `_meta`, icons and tool names

Part of [thread tools (v1)](../thread-tools-v1.md).

**Verified 2026-10-02** against MCP specification 2025-11-25 (basic, "General fields"; server tools):

- `_meta` is reserved by MCP for metadata. A key has an optional prefix (dot-separated labels then a slash) and a name. The name begins and ends alphanumeric and may hold hyphens, underscores and dots. A prefix whose second label is `modelcontextprotocol` or `mcp` is reserved. So `thread-tools/v1` is a valid key and the extension's URI is not.
- A tool may carry `icons` whose `src` is an HTTP(S) URL or a base64 `data:` URI. Consumers MUST treat icon bytes as untrusted, fetch without credentials and keep a strict allow-list of image types. The relay uses only a configured `data:` icon.
- Tool names SHOULD be 1 to 128 characters of letters, digits, `_`, `-`, `.`. The relay's are stricter (64, no dot).
- An unknown tool is a protocol error (`-32602`); a tool's own failure is a result with `isError: true`. Clients SHOULD give tool execution errors to the model and MAY give protocol errors.

**Unverified:**

- that 64 characters is the limit of every model API an agent here uses.
- that an `ask_agent` call of half an hour survives every proxy between agent and endpoint. The 30-second heartbeat is the mitigation, and the agent re-attaches by its `callId`.
