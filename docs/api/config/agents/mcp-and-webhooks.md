# Every key: mcp and webhooks

| Key | Type, default | Replaces |
|---|---|---|
| `mcp.tokensFile` | path; required when `mcp` is mounted. Entries are `{user, tokenEnv, role?}` ([the users](mcp-tokens.md)); `role` is one of `auth.roles` (the built-in `user` and `admin` without them); without one the token has the default role | `MCP_TOKENS_FILE` |
| `mcp.allowedHosts` | list of `host[:port]`; required when `mcp` is mounted | `MCP_ALLOWED_HOSTS` |
| `mcp.allowedOrigins` | list of origins, `[]` | `MCP_ALLOWED_ORIGINS` |
| `mcp.waitMaxSecs` | 1 to 86400, `3600` | `MCP_WAIT_MAX_SECS` |
| `mcp.waitMaxConcurrent` | ≥ 1, `256` | `MCP_WAIT_MAX_CONCURRENT` |
| `mcp.waitMaxPerUser` | ≥ 1, `16` | `MCP_WAIT_MAX_PER_USER` |
| `webhooks.generic.secrets` | 1 or 2 **secrets**, each ≥ 32 bytes; required when `webhook-generic` is mounted | `WEBHOOK_GENERIC_SECRETS` (one variable, comma rule kept) |
| `webhooks.generic.maxSkewSecs` | ≥ 1, `300` | `WEBHOOK_GENERIC_MAX_SKEW_SECS` |
| `webhooks.github.secrets` | 1 or 2 **secrets**; required when `webhook-github` is mounted | `WEBHOOK_GITHUB_SECRETS` (comma rule kept) |
| `webhooks.github.maxAgeSecs` | ≥ 1, `86400` | `WEBHOOK_GITHUB_MAX_AGE_SECS` |
| `memory` | `{}` ([ADR 0091](../../../architecture/09-architecture-decisions.md), [memory](../../memory-v1.md)). **Off by default**: absent, no note is kept and its procedures answer 404 `memory_disabled`. Written: a person keeps their own notes; an agent has no grant until given | none |
