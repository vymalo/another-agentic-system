# A 401, 403 or 404

Part of [Troubleshoot](../troubleshoot.md). The status says which layer answered:

| Answer | From | Meaning |
|---|---|---|
| `401` | the edge (`forward_auth`) | no session: not signed in, or it ended |
| `401` with `WWW-Authenticate: Bearer` | the orchestrator | it read a token and refused it, or got none (ADR 0039) |
| `503` on `/api/…` | the orchestrator | the issuer's keys were never fetched |
| `403` | the orchestrator | signed in, but a role or permission is missing |
| `404` | the orchestrator | another person's thread, for every role, the administrator's included |

**Fix.**

- Edge `401`: sign in again. The client's redirect URI must be `https://` + `host` + `/oauth2/callback`, and the person needs the client role `user` and **Email verified** ([if it stops](../../deploy/if-it-stops.md)).
- `403`: look twice. A person reaches only the agents their roles name, and a role `auth.roles` does not list grants nothing ([who reaches what](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#several-coders-one-per-github-owner), [roles and permissions](../../../api/config/roles-and-permissions/every-key-continued.md#roles-and-permissions)). Give the role the permission, or the person the role.
- `404`: nothing; it is the answer, by design.
