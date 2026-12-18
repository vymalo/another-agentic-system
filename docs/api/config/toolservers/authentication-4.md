# The orchestrator's configuration file: toolServers (12 of 15)

[All parts](../toolservers.md)

- **The token** must be signed with RS256, RS384, ES256 or EdDSA by a key of the issuer's JWKS, and carry `iss` equal to
  `issuer` (one text, not a list), one of `audiences` in `aud`, `exp` and `iat`; 60 seconds of leeway; `email_verified`
  must not be `false`. The user is `userClaim`, trimmed and lower-cased; blank, or with a control character (Unicode Cc: U+0000–U+001F, U+007F–U+009F), it is no user.
  A token with several of these wrong is refused for the first in the order `exp`, `nbf`, `iss`, `aud`, `iat`, `email_verified`, the user. A
  key of the issuer is read as the numbers it holds (a leading zero cut or covered by a sign byte does not make it unusable),
  and every key under the token's `kid` is tried. See [ADR 0033](../../../architecture/09-architecture-decisions.md)
  for the key cache (10 minutes; an unknown `kid` at most once in 30 seconds; an hour of grace) and what is bounded.

- **Responses:** 401 with `WWW-Authenticate: Bearer` for no token or a refused one; **503** with `Retry-After` while the
  issuer's keys cannot be fetched; `/readyz` is 503 until they have been fetched.
