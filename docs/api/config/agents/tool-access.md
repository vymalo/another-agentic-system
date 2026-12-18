# Every key: threadTools, mcp, webhooks

| Key | Type, default | Replaces |
|---|---|---|
| `threadTools.url` | `http(s)` base URL; both or neither with `secret` | `THREAD_TOOLS_URL` |
| `threadTools.secret` | **secret**, ≥ 32 bytes | `THREAD_TOOLS_SECRET` |
| `threadTools.previousSecret` | **secret**, ≥ 32 bytes, not the current one | `THREAD_TOOLS_SECRET_PREVIOUS` |
| `threadTools.tokenTtlSecs` | 60 to 86400, `7200` | `THREAD_TOOLS_TOKEN_TTL_SECS` |
| `threadTools.allowedHosts` | list of `host[:port]`, the host of `url` | `THREAD_TOOLS_ALLOWED_HOSTS` |
