# Where things are

Part of [Local development](../README.md).

| What | URL | Notes |
|---|---|---|
| The chat UI | http://127.0.0.1:8080 | The coder is preselected, and you are signed in as `dev@example.com`: a real oauth2-proxy sends the browser to a mock issuer that approves it. As an administrator, open `http://127.0.0.1:8099/login-as?user=admin@example.com` first |
| The API | `POST http://127.0.0.1:8080/rpc/procedure.<name>` | CrateStack RPC since 0.18 ([`orchestrator/schema`](../../orchestrator/schema)); `Authorization: Bearer <token>` (`dev/auth-header.sh` prints one). A run is the stream procedure `runAgent`; sign-in-free procedures are under `/public/rpc/`. Scripts use [`lib/rpc.sh`](../lib/rpc.sh) (`rpc listAgents`, `rpc getThread threadId="$id"`) |
| The mock issuer | http://127.0.0.1:8099 | `/.well-known/openid-configuration`, `/authorize`, `/token`, `/jwks`, `/login-as?user=`, and for the browser web's public client (ADR 0054) `/revoke`, `/logout`; users: [`mock-oidc/users.json`](../mock-oidc/users.json) |
| MCP | http://127.0.0.1:8080/mcp | Bearer `dev-mcp-token-0123456789abcdef0123456789` (static; not through oauth2-proxy) |
| Webhooks | `POST http://127.0.0.1:8080/webhooks/github` and `/webhooks/ci` | Signed with the dummy secret `dev-webhook-secret-0123456789abcdef0123`; `mock-ci` posts here itself, [`ci-webhook.sh`](../ci-webhook.sh) by hand |
| Probes | http://127.0.0.1:8080/healthz, `/readyz` | |

More: [the mocks](where-2.md).
