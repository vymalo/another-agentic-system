# Prompts: connecting an MCP client

Part of [the MCP prompts](mcp.md).

A client is configured like any MCP server of the deployment: the streamable HTTP transport at `https://<host>/mcp` with `Authorization: Bearer <token>`. The token is an entry of `MCP_TOKENS_FILE` whose `user` is the person whose library is wanted, or an [API key](../api-keys.md) that person made. The same connection gives `start_job` and the library.

Keep the token in an environment variable, here `MCP_KEY`, never in the file.

Codex:

```sh
codex mcp add memory --url https://<host>/mcp --bearer-token-env-var MCP_KEY
```

OpenCode, in `opencode.json`:

```json
{
  "mcp": {
    "memory": {
      "type": "remote",
      "url": "https://<host>/mcp",
      "oauth": false,
      "headers": { "Authorization": "Bearer {env:MCP_KEY}" }
    }
  }
}
```

*Verified* (2026-12-25, run against this server): Codex CLI 0.180.0 listed the tools, OpenCode 1.19.6 connected. *Unverified* (2026-11-24): Claude Code's `claude mcp add --transport http …` is from its documentation.
