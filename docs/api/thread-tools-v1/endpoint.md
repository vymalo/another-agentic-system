# Thread tools: the endpoint

Part of [thread tools (v1)](../thread-tools-v1.md).

- **Route:** `/thread-tools/{threadId}/mcp`. Not under `/mcp`: that mount belongs to the MCP server of [ADR 0019](../../architecture/09-architecture-decisions.md) and would swallow it.
- **A machine route** outside the edge identity (no cookie; `X-Auth-Request-Email` is never read), like the webhooks ([`webhooks.md`](../webhooks.md#routes)). Agents call the orchestrator directly; the edge does not expose it to browsers.
- **MCP streamable HTTP, stateless.** No session id (the specification does not require one, see [verified](verified-mcp-and-tokens.md)), so any replica serves any request. A call gets one JSON response unless the tool streams progress (`ask_agent`, as `wait_for_job` does in ADR 0019).
- **The surface** is `thread-tools` in `ORCH_SURFACES`, behind the Cargo feature `surface-thread-tools` (on by default). A build without it does not read the variables below and refuses the surface.

More: [configuration](endpoint-config.md).
