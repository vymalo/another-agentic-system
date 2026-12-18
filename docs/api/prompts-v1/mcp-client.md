# Prompts: connecting an MCP client

Part of [the MCP prompts](mcp.md).

A client is configured like any MCP server of the deployment: the streamable HTTP transport at `https://<host>/mcp` with `Authorization: Bearer <token>`. The token is an entry of `MCP_TOKENS_FILE` whose `user` is the person whose library is wanted. The same connection gives `start_job` and the library.

Unverified (2026-11-24): each client's own syntax, Claude Code's `claude mcp add --transport http …` and OpenCode's `"mcp": {"<name>": {"type": "remote", "url": …, "headers": {…}}}`, is from that client's documentation and was not run against this server.
