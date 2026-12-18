# The orchestrator's configuration file: userToolServers (1 of 15)

[All parts](../usertoolservers.md)

## Every key (continued)

### `userToolServers`

*Built 2026-10-14 ([ADR 0046](../../../architecture/09-architecture-decisions.md), slice 4a: the section, the composition root and the store), 2026-10-15 (slice 4b: the routes, [`/api/user-tool-servers`](../../../../orchestrator/schema/chat.cstack) and their servers in `GET /api/tool-servers`) and 2026-10-15 (slice 4c: authorizing an OAuth server, its callback and the Client ID Metadata Document). Attaching a person's server to a thread is the next slice.* People can add **MCP servers of their own** (a URL, and how to authenticate to it), and the orchestrator calls them for the person with a credential it keeps for them. The deployment's own [`toolServers`](../toolservers/every-key-continued.md#toolservers) stay as they are and a person's are only ever added on top. **Off unless `enabled: true`**: with it off or absent **nothing is built and nothing is opened**, the keys of `secrets` are only checked, and nothing changes. Adding a server also needs the permission [`tools.user.add`](../roles-and-permissions/every-key-continued.md#roles-and-permissions), which no role holds by default.

What `enabled: true` builds depends on `secrets`:
