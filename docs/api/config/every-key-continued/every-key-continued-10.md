# The orchestrator's configuration file: Every key (continued) (10 of 13)

[All parts](../every-key-continued.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `auth.roles` | map from a role name to `{ permissions, scope?, agents?, maxTier? }` ([Roles and permissions](../roles-and-permissions/every-key-continued.md#roles-and-permissions)); absent: the built-in `user` and `admin`; given: it replaces both, and at least one role. **Under `auth.mode: internal` it needs an `auth.defaultRole` naming one of them** (exit 78 naming both keys): the one local user has no token and so no token's roles, and a role list without a default would leave them none — every route but `/api/me` a 403 | — | now (S15); the `internal` rule 2026-11-29 |
| `auth.roles.<role>.permissions` | list of `agent.read`, `agent.invoke`, `thread.read`, `thread.write`, `thread.share`, `thread.delete`, `artifact.read`, `admin`, `tools.user.add`, `prompts.share`, `account.link`, `account.delete`, `apikey.create`; required, may be empty (a role that is known and grants nothing) | — | now (S15) |
