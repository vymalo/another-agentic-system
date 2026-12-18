# Thread tools: signed servers and MCP 2026-07-28

Part of [the relay as built, calls and wording](relay-built-calls.md).

- **Signing and MCP `2026-07-28`** ([ADR 0080](../../architecture/09-architecture-decisions.md)).
  - A `toolServers` entry with `protocol: "2026-07-28"` is opened with `server/discover`, not `initialize`.
  - One with `signing` is sent no bearer. Every HTTP request carries one `Tool-Request-Claims` header: the handshake, each listing page and the call.
  - The header binds the request, the thread and the thread's owner (`ToolCtx.owner`, whichever agent calls and whoever asked it). So the tool server can authorise the person.
  - The relay gives the client a copy of the endpoint that says for whom, for a signed server only. Others learn neither thread nor person.
  - The wire contract is [`signed-tool-requests-v1.md`](../signed-tool-requests-v1.md). A signed request that cannot be made is a failed call ("... is not set up for use"), never an unsigned one.
