# The orchestrator's configuration file: toolServers (2 of 15)

[All parts](../toolservers.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `toolServers[].description` | at most 500 characters of one line, none. Shown by the picker, and told to the agent (`attached` of its message) | — | now |
| `toolServers[].url` | `http(s)` URL with a host, **no user name, password, query or fragment** (a credential goes in `bearer` or `headers`); required. An `http` URL with a credential logs a warning at startup, naming the server | — | now |
| `toolServers[].icon` | a `data:` URI, `data:image/(svg+xml\|png\|webp);base64,…`, at most 8 KiB, none. The screen draws it as it is: an icon at a URL is never fetched (open question 38), and the icons the server offers itself are dropped | — | now |
| `toolServers[].bearer` | **secret**, none; sent as `Authorization: Bearer <value>` on the orchestrator's own requests | — | now |
| `toolServers[].headers` | map from a header name to a **secret**, none. A name is letters, digits and `-`; `Authorization` (use `bearer`), `Accept`, `Content-Type`, `Host`, `Mcp-Session-Id`, `Mcp-Protocol-Version` and `Last-Event-ID` are refused, whatever their case, and a name twice that differs only by case is too. A resolved value must be one a header can hold (visible ASCII, no line break) | — | now |
