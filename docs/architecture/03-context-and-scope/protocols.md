# Protocols

The orchestrator is a server and a client of each protocol. Back to [Context and scope](../03-context-and-scope.md).

| Protocol | As server (input) | As client (output) | Status |
|---|---|---|---|
| A2A | Other agents hand it jobs | Delegates each thread to a configured A2A agent | Partial: client built (`orch-agent-a2a`), server planned (ADR 0012) |
| MCP | Any MCP client calls `start_job`, `get_job`, `wait_for_job`, `answer`, `cancel_job`, `list_agents`, `search_threads`, `list_threads`, `get_thread`, `memory_scopes`, `memory_search` | Calls tools: GitHub, docs, search | Partial: server built, client built |
| AG-UI | The web `POST`s a `RunAgentInput` and attaches to a thread's connect stream | Streams the event log as AG-UI events | Experimental, built; the default surface |

## MCP

- Server: `orch-surface-mcp`, streamable HTTP, stateless, bearer tokens. It goes straight to `App`, not through the inbox (ADR 0019).
- Client: the `ToolServerClient` port and `orch-tools-mcp` (ADR 0024).
- Relay: calls the servers a person attached, for the agent, on the thread-tools endpoint (`orch-surface-thread-tools`, feature `tool-relay`; ADR 0024, ADR 0046). Verified 2026-11-27 against `cargo xtask dev e2e tools`.

## AG-UI

`orch-surface-agui` over `orch-agui-projection` and `orch-agui-proto`. It streams text, activities (status, artifacts, A2UI surfaces), interrupts, subagent invocations and run outcomes. See [AG-UI binding](../../api/agui.md).
