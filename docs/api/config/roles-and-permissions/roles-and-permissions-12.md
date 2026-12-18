# The orchestrator's configuration file: Roles and permissions (12 of 18)

[All parts](../roles-and-permissions.md)

| Permission | What it lets the person do |
|---|---|
| `apikey.create` | Make an API key **of one's own** (`createApiKey`, [`trusted-components-v1.md`](../../trusted-components-v1/api-key-create.md), [ADR 0083](../../../architecture/09-architecture-decisions.md)). It takes no scope. **No role holds it by default, the chart does not grant it, and `admin` does not imply it**; a deployment lists it for the roles it chooses. A key holds only permissions its maker holds when it is made, never `apikey.create`, `account.delete` or `tools.user.add`. Listing and revoking one's own keys need `thread.read` only, and a key cannot do either. A key is accepted as `Authorization: Bearer ak_…` ([API keys as credentials](../../api-keys.md)) |
