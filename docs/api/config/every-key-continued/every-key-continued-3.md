# The orchestrator's configuration file: Every key (continued) (3 of 13)

[All parts](../every-key-continued.md)

The file is read once at start. **Rollout:** a `sub` deployment must write subs in its tokens file (ANR-1163), or it exits 78 at start. And, since ANR-1186, so must a deployment on another claim write what that claim yields. An e-mail user stays valid there only when the claim yields an e-mail. (*unverified*: `preferred_username` is an e-mail address at many providers, an `oid` is a GUID). One that does not match is not refused but names nobody who signs in. So its jobs are not in their thread list. Check the file's users against the claim before the roll out. Also since ANR-1186, a `tokenEnv` outside `[A-Z_][A-Z0-9_]*` (a lower-case variable name, say) is exit 78 at start: rename the variable

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `mcp.allowedHosts` | list of `host[:port]`; required when `mcp` is mounted | `MCP_ALLOWED_HOSTS` | now |
| `mcp.allowedOrigins` | list of origins, `[]` | `MCP_ALLOWED_ORIGINS` | now |
| `mcp.waitMaxSecs` | 1 to 86400, `3600` | `MCP_WAIT_MAX_SECS` | now |
| `mcp.waitMaxConcurrent` | ≥ 1, `256` | `MCP_WAIT_MAX_CONCURRENT` | now |
| `mcp.waitMaxPerUser` | ≥ 1, `16` | `MCP_WAIT_MAX_PER_USER` | now |
