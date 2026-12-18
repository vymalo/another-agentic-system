# The orchestrator's configuration file: Every key (continued) (8 of 13)

[All parts](../every-key-continued.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `auth.followRoles.maxAgeHours` | 1 to 720, 168 (seven days): how old the roles last seen for a person may be when an API key that follows its maker is used. Needs `auth.jwt.rolesClaim`; without one the process does not start with this section, and a deployment with no roles claim keeps no record. Each request a person makes with their own credential that carries roles records them (at most once an hour while they do not change); a request made with a key never does, and a credential with no roles never does. The record is erased with the account. The chart sets it with the value `auth.followRoles.maxAgeHours` ([chart README](../../../../deploy/chart/README.md#follow-roles)) | — | now (read by an API key that follows its maker, [API keys](../../api-keys.md#the-roles-of-a-key)); draft ADR amendment to ADR 0083 |
