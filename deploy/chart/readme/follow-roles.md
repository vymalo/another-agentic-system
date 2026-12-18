# Follow roles

Part of the [chart](../README.md).

| Value | Renders | Rule |
|---|---|---|
| `auth.followRoles.maxAgeHours` | `auth.followRoles.maxAgeHours` | A whole number of hours, 1 to 720, or `null` (the default: no key is written and the orchestrator's own 168 hours, seven days, apply). It is how old the roles last seen for a person may be when an API key that follows its maker is used ([API keys](../../../docs/api/api-keys.md#the-roles-of-a-key)). The render refuses it with `auth.mode: edge`, which has no roles claim |
