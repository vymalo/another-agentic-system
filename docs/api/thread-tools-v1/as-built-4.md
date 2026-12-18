# A2A extension: thread tools (v1): As built, part 4

Part 4 of [A2A extension: thread tools (v1): As built](as-built.md).

- **A server can be signed for, and speak MCP `2026-07-28`** (*2026-11-02*, [ADR 0080](../../architecture/09-architecture-decisions.md)).
  A `toolServers` entry with `protocol: "2026-07-28"` is opened with `server/discover`, not `initialize`; one with `signing` is sent
  **no bearer**: every HTTP request the relay makes to it (the handshake, each page of the listing, the call) carries one
  `Tool-Request-Claims` header, a signed object that binds the request and **the thread of the call and the thread's owner**
  (`ToolCtx.owner`: the person the tool runs for, whichever agent calls it and whoever asked that agent), so the tool server can
  authorise the person. The relay hands the client a copy of the endpoint that says for whom, for a signed server only; any other
  server is called as before and learns neither the thread nor the person. The wire contract, which a tool server is written against,
  is [`signed-tool-requests-v1.md`](../signed-tool-requests-v1.md). A signed request that cannot be made is a failed call ("... is not set up
  for use"), never an unsigned one.

Next: [part 5](as-built-5.md).
