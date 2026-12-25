# orch-surface-mcp

This is the MCP server surface. An MCP client (any [streamable HTTP](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) one) gives the orchestrator a job. It follows the job with six tools at `/mcp`: `list_agents`, `start_job`, `get_job`, `wait_for_job`, `answer` and `cancel_job`. Three more find and read the person's own threads: `search_threads`, `list_threads` and `get_thread` ([reference](docs/threads.md)). `memory_scopes` and `memory_search` read what a person's API key lets them read of their memory ([reference](docs/memory.md)).

A caller sends a bearer: a token of `MCP_TOKENS_FILE`, or an API key a person made (`ak_…`). A key acts as its maker, cut to its scopes. The server also serves the caller's prompts (see [ADR 0019](../../../docs/architecture/09-architecture-decisions.md)).

`answer` takes the person's `Prompt-User-Signature` header when present and checks it as the AG-UI run does. `p` is over `thread` (the job id), `agent` (the thread's agent) and `msg`. `msg` is the id of the interrupt the thread is blocked on, empty when not blocked. It is `int-<seq>`, found by replaying the events through the AG-UI projector, as a resume signs it. `content` is `text` as a JSON string, with no `forwardedProps`. It forwards the envelope with its binding. An envelope that is not the call's is dropped. A call with none sends the agent none. A static token names no client. Nothing is refused. Test. `tests/tools.rs`.

An adapter over [`orch-app`](../app/README.md)'s `App` ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)). Depends on `App`, [`orch-core`](../core/README.md), `orch-ports`, [`orch-api`](../api/README.md), `orch-agui-projection`, [`rmcp`](https://crates.io/crates/rmcp) 3.5. It calls `App` directly, not through the inbox: the caller is authenticated and waits. Feature `surface-mcp` of the [binary](../../bin/orchestrator/README.md), default on; name `mcp`.

[Environment variables](docs/env.md).
