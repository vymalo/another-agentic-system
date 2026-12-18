# Agents, model and tools

Back to [adapters](../05-orchestrator-adapters.md).

| Crate | What it is | Implements |
|---|---|---|
| `orch-agent-a2a` | The A2A client: card discovery, streaming delegation, resubscribe, polling, cancel. | `AgentClient` |
| `orch-agent-adam` | Local adam-rs agents. Feature `server`: the runtime on the orchestrator's Postgres. Feature `embedded`: `adam-engine` on SQLite. | `AgentClient`; the binary routes by transport with `ByTransport` |
| `orch-tools-mcp` | The orchestrator as an MCP client over streamable HTTP, with a timeout and a bound on results. | `ToolServerClient` |
| `orch-model-openai` | One `POST {base}/responses` call carrying the person's signed prompt. | `ChatModel` |
| `orch-leaf` | The orchestrator's signing leaf: its source, renewal, and signing a call. | None; used by the A2A and model adapters and the binary |

The A2A adapter also uses `orch-a2a-mapping`, `orch-prompt-envelope` and `orch-thread-token`; the local agents use `orch-pg-connect`; the tool client uses `orch-signed-request`.
