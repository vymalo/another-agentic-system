# What it keeps, and what it owes

| Where | What | Secret |
|---|---|---|
| `AccountLinks` | GitHub id and login, the state, two times | no |
| `SecretStore`, key `link:github` | access token, refresh token, when the access token ends | sealed |
| `SecretStore`, key `link:github#flow` | PKCE verifier, redirect address, digest of the state, until the flow is used | sealed |
| `PendingAuthorizations`, target `link:github` | digest of the `state`, the person, its end | no |

## What it owes

- **A state is the begun person's.** An unknown, used, ended or foreign `state` is one answer, `UnknownFlow`. A foreign `state` is burned: the stranger's flow ends and the lured person learns nothing.
- **Expiring tokens only.** No `expires_in` or `refresh_token`: refused, token revoked, nothing kept.
- **One account, one person.** A second person gets `AccountTaken`, and the token just made is revoked (the token, not the grant, which would end the first link).
- **A link needs tokens.** If they cannot be sealed, the row is removed and the token revoked.
- **Unlink is revoke, then delete.** GitHub down keeps the link unless the caller forces removal.
- **One refresh at a time.** A refresh token is used once: a per-person lock in a process, compare-and-swap on the sealed tokens across processes. A refused refresh first looks for tokens another replica just renewed.
- **No secret escapes.** Tokens, verifier, client secret and code appear in no error, log or `Debug`. Such a type prints `[redacted]` and wipes on drop (not the HTTP client's and JSON parser's own buffers).
