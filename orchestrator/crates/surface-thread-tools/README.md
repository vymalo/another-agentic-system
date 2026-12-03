# orch-surface-thread-tools

The thread-tools surface ([`thread-tools/v1`](../../../docs/api/thread-tools-v1.md)): **one MCP endpoint per thread**,
at `/thread-tools/{threadId}/mcp`, for the agent that is working on that thread. An agent whose card lists the extension
receives `{url, token, expiresAt}` in the metadata of the A2A message and calls this endpoint with the token as a bearer.
Today it serves two tools, `get_ui_catalog` (the refetch seam of [ADR 0023](../../../docs/architecture/09-architecture-decisions.md)) and `turn_output` (the agent announces its answer for the turn, [ADR 0031](../../../docs/architecture/09-architecture-decisions.md));
the tools of the MCP servers attached to the thread (the **relay**, slice 8, [below](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/crates/surface-thread-tools/README.md#the-relay)) and `ask_agent` (slice 10, [below](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/crates/surface-thread-tools/README.md#ask_agent)) are added through the provider seam below, and so is `request_upload` ([below](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/crates/surface-thread-tools/README.md#request_upload)).

## Where it sits

An adapter over [`orch-app`](../app/README.md)'s `App`, like every inbound surface
([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)): it depends on `App`,
[`orch-core`](../core/README.md), `orch-ports` (the `Ports` bound), [`orch-api`](../api/README.md) (the shared
`SurfaceRoutes`, problems and `is_host_authority`) and [`orch-thread-token`](../thread-token/README.md) (the token), and
on [`rmcp`](https://crates.io/crates/rmcp) 3.5 for the protocol. It is a Cargo feature of the binary
([`orchestrator`](../../bin/orchestrator/README.md), `surface-thread-tools`, on by default) and is mounted by
`ORCH_SURFACES` (name `thread-tools`). The route is a [machine route](../api/README.md): outside the identity layer, no
cookie, `X-Auth-Request-Email` never read, and **not under `/mcp`**, which belongs to
[`orch-surface-mcp`](../surface-mcp/README.md) (a path under that mount would collide with it).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Tests
