# The orchestrator's configuration file: Every key (continued) (1 of 13)

[All parts](../every-key-continued.md)

## Every key (continued)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `threadTools.url` | `http(s)` base URL; both or neither with `secret` | `THREAD_TOOLS_URL` | now |
| `threadTools.secret` | **secret**, ≥ 32 bytes | `THREAD_TOOLS_SECRET` | now |
| `threadTools.previousSecret` | **secret**, ≥ 32 bytes, not the current one | `THREAD_TOOLS_SECRET_PREVIOUS` | now |
| `threadTools.tokenTtlSecs` | 60 to 86400, `7200` | `THREAD_TOOLS_TOKEN_TTL_SECS` | now |
| `threadTools.allowedHosts` | list of `host[:port]`, the host of `url` | `THREAD_TOOLS_ALLOWED_HOSTS` | now |
|  `mcp.tokensFile` | path; required when `mcp` is mounted. Its format is `{user, tokenEnv, role?}`: the optional `role` is one of `auth.roles` (the built-in `user` and `admin` without them); without one the token has the default role. **`user` is the person the jobs belong to** (ANR-1163, [ADR 0108](../../../architecture/09-architecture-decisions.md)): | `MCP_TOKENS_FILE` | now; `role`: S15, ADR 0033; `sub` users: ANR-1163; other claims: ANR-1186  |
