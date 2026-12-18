# The orchestrator's configuration file: Every key (continued) (7 of 13)

[All parts](../every-key-continued.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `auth.jwt.userClaim` | the claim whose value is the user, `email`. A deployment behind its own BFF, which presents the BFF's token, sets `sub`: the person is then the token's subject (and the token's `aud` names the orchestrator, `auth.jwt.audiences: [orchestrator]`). Its value must be text that is not blank and has no control character (Unicode Cc: U+0000–U+001F, U+007F–U+009F), or the token is refused | — | now; the control character 2026-10-16 |
| `auth.jwt.rolesClaim` | a dotted path (`realm_access.roles`, `groups`), none (no roles) | — | now; read into `Principal.roles`, which `auth.roles` maps to permissions (S15) |
