# A person's prompt library (v1): The routes, in short, part 6

Part 6 of [A person's prompt library (v1): The routes, in short](the-routes-in-short.md).

A client is configured like any MCP server of the deployment: the streamable HTTP transport at `https://<host>/mcp`
with `Authorization: Bearer <token>`, the token of an entry of `MCP_TOKENS_FILE` whose `user` is the person whose library
is wanted. The tool and prompt set is the server's, so the same connection gives `start_job` and the library.
*Unverified* (2026-11-24): each client's own configuration syntax — Claude Code's `claude mcp add --transport http …`
and OpenCode's `"mcp": {"<name>": {"type": "remote", "url": …, "headers": {…}}}` — is from that client's documentation
and was not run against this server.

Next: [Limitations (what this is not)](the-routes-in-short-7.md).
