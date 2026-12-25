# `ApiKeyCreate`: what a key may hold

| Rule | Value |
|---|---|
| Scopes | Permission names the person holds now, or [parts of their memory](../api-keys.md#memory), 1 to 32. Never `apikey.create` (a key does not make keys), `account.delete` or `tools.user.add`. Anything else is 422 `scope_not_grantable` |
| Expiry | Required: `expiresInDays` 1 to 90, 30 when absent. The agent's hint may name up to 3650, and the client shows at most 90 |
| Count | At most 10 keys still good per person. The eleventh is 409 `too_many_api_keys`. Expired keys are removed first |
| Name | 1 to 80 characters, no control character |
| Roles | `roles` of `createApiKey`: `snapshot` (default) or `follow`. The person ticks it in the card. **The agent's hints never carry it.** `follow` is 422 `follow_roles_unavailable` where the deployment reads no roles claim ([API keys as credentials](../api-keys/roles.md)) |

![The client makes an API key; the agent gets only the receipt](api-key-rules.svg)
