# A2A extension: thread tools (v1): The message, part 5

Part 5 of [A2A extension: thread tools (v1): The message](the-message.md).

The addressed agent's message is still sent without the grant in that case. A card without the URI still gets the plain message, ask or not.

### The `attached` member

*Built 2026-10-02 (slice 8, first half).* When MCP servers are attached to the thread ([ADR 0024](../../architecture/09-architecture-decisions.md)), the metadata above also has `attached`:

```json
{"https://agents.vymalo.com/a2a/extensions/thread-tools/v1": {
  "url": "https://orchestrator.example/thread-tools/1b4e28ba-2fa1-11d2-883f-0016d3cca427/mcp",
  "token": "<the JWT>",
  "expiresAt": "2026-10-02T14:00:00Z",
  "attached": [
    {"server": "websearch", "name": "Web search", "description": "Search the web."}
  ]
}}
```

| Member | Meaning |
|---|---|
| `server` | The server's id, as the deployment lists it: `^[a-z0-9][a-z0-9-]{0,30}$`. It is the prefix of the server's tools on the endpoint (`websearch__search`). |
| `name` | The display name, 1 to 80 characters. |
| `description` | Optional, at most 500 characters. |

Next: [part 6](the-message-6.md).
