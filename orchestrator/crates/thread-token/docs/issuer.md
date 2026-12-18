# The issuer

| Item | What |
|---|---|
| `ThreadToolsIssuer::new(keys, base_url, ttl)` | the address agents reach the orchestrator at (`http(s)`, a host, optional port and path prefix; no credentials, query or fragment) and the lifetime (whole seconds, `MIN_TTL_SECS` 60 to `MAX_TTL_SECS` 86 400; `DEFAULT_TTL_SECS` 7200). `IssuerError` for an unusable URL or lifetime |
| `issuer.grant(&ToolsGrant, message_id, now)` | `{url, token, expires_at}`: the endpoint `<base>/thread-tools/<threadId>/mcp`, the token, its `exp`. A grant whose fields disagree (`ToolsGrant::is_consistent`) is never minted |
| `issuer.url_for(thread)`, `.base_url()`, `.host()`, `.keys()`, `.ttl()` | the thread's endpoint; the base URL without a trailing slash; the base URL's `Host` value |
