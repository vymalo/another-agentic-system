# Every key: toolServers

*Built 2026-10-02* ([ADR 0024](../../../architecture/09-architecture-decisions.md)). The MCP servers a person may attach to a conversation, **the deployment's own list**. A person cannot enter a URL here. With [`userToolServers`](user-tool-servers.md) on, a person with `tools.user.add` adds their own on top. A list of at most 64 servers in the order the web shows them. Absent or empty, nothing is attachable. The orchestrator calls a server on the agent's behalf and holds its credentials ([the relay](../../thread-tools-v1/attached-servers-and-the-relay-slice-8.md), behind the Cargo feature `tool-relay`, on by default). 

| Key | Type, default |
|---|---|
| `toolServers[].id` | `a-z`, `0-9`, `-`, starting with a letter or digit, 1 to 31 characters, **unique**; required. What a thread records and the prefix of the server's tools on the thread's endpoint (`<id>__<tool>`): no `_`, so the first `__` is the split |
| `toolServers[].name` | 1 to 80 characters of one line, not blank; required |
| `toolServers[].description` | at most 500 characters of one line, none. Shown by the picker and told to the agent (`attached` of its message) |
| `toolServers[].url` | `http(s)` URL with a host, **no user name, password, query or fragment** (credentials go in `bearer` or `headers`); required. An `http` URL with a credential warns at startup naming the server |
| `toolServers[].icon` | a `data:` URI, `data:image/(svg+xml\|png\|webp);base64,…`, at most 8 KiB, none. Drawn as is: an icon at a URL is never fetched and the server's own icons are dropped |
