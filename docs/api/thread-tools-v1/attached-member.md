# Thread tools: the `attached` member

Part of [the message](the-message.md).

When MCP servers are attached to the thread ([ADR 0024](../../architecture/09-architecture-decisions.md)) the metadata also has `attached`:

```json
"attached": [{"server": "websearch", "name": "Web search", "description": "Search the web."}]
```

| Member | Meaning |
|---|---|
| `server` | The server's id, `^[a-z0-9][a-z0-9-]{0,30}$`; the prefix of its tools (`websearch__search`) |
| `name` | Display name, 1 to 80 characters |
| `description` | Optional, at most 500 characters |

- It is a hint for the model's instructions, not the list of tools. `tools/list` is the truth, computed per request, so a server attached later is listed from the next request on and a detached one is gone.
- It lists the servers attached at the moment of the send that the thread's agent may use. A server whose `agents` list leaves the agent out is never attached to its threads. At most 16 are listed, ordered by id, and the member is omitted when there are none.
- A thread with servers and an agent whose card lacks the extension gets nothing, and the screen says so before the person sends.
- It never carries a URL, header or credential: the agent reaches a server only through the endpoint.
- An asked agent ([`ask_agent`](ask-agent.md)) gets the servers allowed for it.

The dispatcher reads the set when it sends. A retry sends what is attached then. The adapter writes `attached` only into a message that carries the grant.
