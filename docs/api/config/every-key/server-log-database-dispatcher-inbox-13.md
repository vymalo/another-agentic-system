# The orchestrator's configuration file: Every key (14 of 15)

[All parts](../every-key.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `inbox.leaseSecs` | ≥ 3, `30` | `INBOX_LEASE_SECS` | now |
| `inbox.pollSecs` | ≥ 1, `2` | `INBOX_POLL_SECS` | now |
| `inbox.parkedTtlSecs` | ≥ 1, `86400` | `INBOX_PARKED_TTL_SECS` | now |
| `inbox.maxAttempts` | ≥ 1, `10` | `INBOX_MAX_ATTEMPTS` | now |

#### The base path

`server.basePath` moves every route of the orchestrator under one path. With `basePath: /chat`:

| Served under `/chat` | Stays at the root |
|---|---|
| the resource API (`/chat/api/...`) and its public routes (`/chat/api/public/...`) | `/healthz` and `/readyz`, so probes do not move |
| the AG-UI routes (`/chat/agui/...`) | `/metrics` |
| the MCP server (`/chat/mcp`), the thread tools (`/chat/thread-tools/...`) and the webhooks (`/chat/webhooks/...`) | the thread tools on [the agents' listener](../the-internal-listener-the-run-routes/the-internal-listener-the-run-routes-6.md#the-agents-listener), when there is one |
| the OAuth callback (`/chat/api/user-tool-servers/oauth/callback`) and the client metadata document | |
| the API catalogue (`/chat/.well-known/api-catalog`) | |

The change is a hard cutover: the old paths answer `404` before identity, with no alias. The default, `/`, serves
every route where it was before.

What follows the base path:
