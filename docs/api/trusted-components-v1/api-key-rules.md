# `ApiKeyCreate`: what a key may hold

| Rule | Value |
|---|---|
| Scopes | Permission names the person holds now, 1 to 32. Never `apikey.create` (a key does not make keys), `account.delete` or `tools.user.add`. Anything else is 422 `scope_not_grantable` |
| Expiry | Required: `expiresInDays` 1 to 90, 30 when absent. The agent's hint may name up to 3650, and the client shows at most 90 |
| Count | At most 10 keys still good per person. The eleventh is 409 `too_many_api_keys`. Expired keys are removed first |
| Name | 1 to 80 characters, no control character |
| Roles | `roles` of `createApiKey`: `snapshot` (default) or `follow`. The person ticks it in the card. **The agent's hints never carry it.** `follow` is 422 `follow_roles_unavailable` where the deployment reads no roles claim ([API keys as credentials](../api-keys/roles.md)) |

```mermaid
sequenceDiagram
  accTitle: Interaction: the client makes an API key for the person
  participant A as Agent
  participant O as Orchestrator
  participant C as Client
  participant API as Orchestrator API
  A-->>O: Message metadata {component: ApiKeyCreate, hints}
  O->>C: ACTIVITY_SNAPSHOT vymalo.trustedRequest
  C->>API: createApiKey (the person's credentials)
  API-->>C: the key, once, and its id and last4
  C->>O: ui_action with the receipt, never the key
  O->>A: the action, the receipt only
```
