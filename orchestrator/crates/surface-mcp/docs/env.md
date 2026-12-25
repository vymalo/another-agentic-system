# Environment

No Cargo features. The crate reads no environment: the binary reads these and builds an `McpConfig`.

| Variable | Meaning |
|---|---|
| `ORCH_SURFACES` | include `mcp` to mount this crate |
| `MCP_TOKENS_FILE` | YAML list of `{user, tokenEnv}`; without it, only people's own API keys get in. The binary checks `user` against `auth.jwt.userClaim`: an e-mail address (`email`, or a header mode), the provider's `sub` (ADR 0108), or whatever the claim yields. The principal has an `email` only when `user` has an `@` |
| `MCP_TOKEN_<NAME>` | what `tokenEnv` names: the secret bearer token, at least 32 bytes; unset, empty or shorter is a startup error |
| `MCP_ALLOWED_HOSTS` | accepted `Host` values, comma separated, each `host` or `host:port` (a URL or `*` is a startup error); required with `mcp` |
| `MCP_ALLOWED_ORIGINS` | browser origins let through (`https://app.example.com`, comma separated); default none |
| `ORCH_PUBLIC_URL` | the chat's public origin; without it `start_job` has no `web_url` |
| `MCP_WAIT_MAX_SECS` | the largest `timeout_secs` of `wait_for_job`: 1 to 86400, default 3600 |
| `MCP_WAIT_MAX_CONCURRENT`, `MCP_WAIT_MAX_PER_USER` | open waits per process (256) and per user (16); at least 1 |
