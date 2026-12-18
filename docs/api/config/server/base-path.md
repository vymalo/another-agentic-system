# The base path

`server.basePath: /chat` moves every route under one path. A hard cutover: the old paths answer `404` before identity. The default `/` serves every route where it was.

| Served under `/chat` | Stays at the root |
|---|---|
| the resource API (`/chat/api/...`) and its public routes | `/healthz` and `/readyz` (probes do not move) |
| the AG-UI routes, the MCP server, the thread tools, the webhooks | `/metrics` |
| the OAuth callback and the client metadata document | the thread tools on [the agents' listener](../listeners/internal-and-agent-listeners.md) |
| the API catalogue (`/chat/.well-known/api-catalog`) | |

- The links the orchestrator hands out start with it. They are the `Location` of a fork, child session and attachment, an attachment's `url`, and the `href` of a kept file in AG-UI frames.
- The default catalogue entry is `<origin>/chat/api`; the catalogue is `<origin>/chat/.well-known/api-catalog`. A link you write in `catalog` is kept as written.
- `userToolServers.oauth.callbackUrl` must have the path `/chat/api/user-tool-servers/oauth/callback`; `clientMetadataUrl` a path under `/chat`.
- `threadTools.url` is the address agents call. Include the base path when they reach the orchestrator directly (`http://orchestrator:8080/chat`). With `server.agentListener` they call that listener, which serves at the root: `http://orchestrator:8082`.

The web of this repository calls `/api` and `/agui` at the root and ignores a base path. Set one only where a gateway or a BFF is the caller. The chart refuses one other than `/` while its edge is on.
