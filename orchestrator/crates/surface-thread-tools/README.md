# orch-surface-thread-tools

The thread-tools surface ([`thread-tools/v1`](../../../docs/api/thread-tools-v1.md)) is one MCP endpoint per thread at `/thread-tools/{threadId}/mcp`, for the agent working on that thread. An agent whose card lists the extension receives `{url, token, expiresAt}` in the metadata of the A2A message. It calls the endpoint with the token as a bearer.

Serves `get_ui_catalog` (the refetch seam of [ADR 0023](../../../docs/architecture/09-architecture-decisions.md)) and `turn_output` (the agent announces its answer for the turn, [ADR 0031](../../../docs/architecture/09-architecture-decisions.md)). Others come through the provider seam: the relay of attached MCP servers (slice 8), `ask_agent` (slice 10), `request_upload`, `checkpoint`, `read_thread`, the memory tools: [providers](docs/providers.md).

An adapter over [`orch-app`](../app/README.md)'s `App` ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)). It depends on `App`, [`orch-core`](../core/README.md), `orch-ports`, [`orch-api`](../api/README.md), [`orch-thread-token`](../thread-token/README.md) and [`rmcp`](https://crates.io/crates/rmcp) 3.5. Feature `surface-thread-tools` of the binary (default on), mounted by `ORCH_SURFACES` (`thread-tools`). A [machine route](../api/README.md): outside the identity layer, no cookie, `X-Auth-Request-Email` never read, not under `/mcp` (that is [`orch-surface-mcp`](../surface-mcp/README.md)'s).

- [Providers](docs/providers.md)
- [The lease of a GitHub token](docs/lease.md), [renewal and rate limit](docs/renew.md)
- [The keys of `identity/v1`](docs/jwks.md)
