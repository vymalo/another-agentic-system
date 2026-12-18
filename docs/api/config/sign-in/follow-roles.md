# Every key: auth.followRoles

| Key | Type, default | Meaning |
|---|---|---|
| `auth.followRoles.maxAgeHours` | 1 to 720, `168` | How old the roles last seen for a person may be when an API key that follows its maker is used ([API keys](../../api-keys/roles.md)). Needs `auth.jwt.rolesClaim` (without one the process does not start with this section). Each request a person makes with their own credential that carries roles records them (at most once an hour while they do not change); a key never does. The record is erased with the account. Chart: `auth.followRoles.maxAgeHours` ([chart README](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/readme/follow-roles.md)) |
