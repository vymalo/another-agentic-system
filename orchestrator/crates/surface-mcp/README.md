# orch-surface-mcp

The MCP server surface. An MCP client (any [streamable HTTP](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) client) gives the orchestrator a job and follows it with six tools at `/mcp`: `list_agents`, `start_job`, `get_job`, `wait_for_job`, `answer`, `cancel_job`. It also serves the caller's prompt library as MCP prompts. [ADR 0019](../../../docs/architecture/09-architecture-decisions.md).

`answer` takes the person's `Prompt-User-Signature` header when present and checks it as the AG-UI run does: `p` over `thread` = the job id, `agent` = the thread's agent, `msg` = the id of the interrupt the thread is blocked on (`int-<seq>`, found by replaying the events through the AG-UI projector, as a resume signs it; empty when not blocked), `content` = `text` as a JSON string, no `forwardedProps`. It forwards the envelope with its binding. An envelope that is not the call's is dropped; a call with none sends the agent none. A static token names no client: nothing is refused. Test: `tests/tools.rs`.

An adapter over [`orch-app`](../app/README.md)'s `App` ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)). Depends on `App`, [`orch-core`](../core/README.md), `orch-ports`, [`orch-api`](../api/README.md), `orch-agui-projection`, [`rmcp`](https://crates.io/crates/rmcp) 3.5. It calls `App` directly, not through the inbox: the caller is authenticated and waits. Feature `surface-mcp` of the [binary](../../bin/orchestrator/README.md), default on; `ORCH_SURFACES` name `mcp`.

[Environment variables](docs/env.md).
