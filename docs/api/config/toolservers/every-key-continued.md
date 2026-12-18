# The orchestrator's configuration file: toolServers (1 of 15)

[All parts](../toolservers.md)

## Every key (continued)

### `toolServers`

*Built 2026-10-02 ([ADR 0024](../../../architecture/09-architecture-decisions.md), slice 8).* The MCP servers a person may
attach to a conversation, **the deployment's own list**: a person cannot enter a URL here (with [`userToolServers`](../usertoolservers/every-key-continued.md#usertoolservers) on, a person with `tools.user.add` adds servers of their own on top, ADR 0046). A list of at most 64 servers, in the
order the web shows them; absent or empty, nothing is attachable. The orchestrator will call a server on the agent's behalf
and holds its credentials ([the relay](../../thread-tools-v1/attached-servers-and-the-relay-slice-8.md#attached-servers-and-the-relay-slice-8), built behind the binary's feature `tool-relay`, on by default); the
application, the API and the log hold only the part that is not secret. Replaces nothing: it has no variable.

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `toolServers[].id` | `a-z`, `0-9`, `-`, starting with a letter or a digit, 1 to 31 characters, **unique**; required. What a thread records and the prefix of the server's tools on the thread's endpoint (`<id>__<tool>`): no `_`, so the first `__` is the split | — | now |
| `toolServers[].name` | 1 to 80 characters of one line, not blank; required | — | now |
