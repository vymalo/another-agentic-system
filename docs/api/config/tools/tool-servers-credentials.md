# Every key: toolServers credentials

| Key | Type, default |
|---|---|
| `toolServers[].bearer` | **secret**, none; sent as `Authorization: Bearer <value>` on the orchestrator's own requests |
| `toolServers[].headers` | map from a header name to a **secret**, none. A name is letters, digits and `-`; `Authorization` (use `bearer`), `Accept`, `Content-Type`, `Host`, `Mcp-Session-Id`, `Mcp-Protocol-Version` and `Last-Event-ID` are refused whatever their case, and so is a name twice that differs only by case. A resolved value must be visible ASCII with no line break |
| `toolServers[].timeoutSecs` | 1 to 600, `120`; the longest one call may take |
