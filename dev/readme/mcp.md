# Connect Claude Code over MCP

Part of [Local development](../README.md). The stack serves the orchestrator's MCP server at `http://127.0.0.1:8080/mcp` (ADR 0019):

```sh
claude mcp add --transport http orchestrator http://127.0.0.1:8080/mcp \
  --header "Authorization: Bearer dev-mcp-token-0123456789abcdef0123456789"
```

[`mcp.json.example`](../mcp.json.example) is the same for a client that reads JSON (Claude Code's `.mcp.json`, opencode). Ask Claude to list the agents and start a job on `mock-coder`. The tools are `list_agents`, `start_job`, `get_job`, `wait_for_job`, `answer`, `cancel_job`, `search_threads`, `list_threads`, `get_thread`, `memory_scopes`, `memory_search`; `start_job` returns a `web_url`. The job is also in the chat, as the token belongs to `dev@example.com`. *Claude Code and opencode against this server have not been run; `curl` and rmcp's client have.*
