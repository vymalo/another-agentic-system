# The orchestrator's configuration file: Every key (continued) (9 of 13)

[All parts](../every-key-continued.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `auth.dpop.publicOrigins` | list of at least one `http(s)` origin (`https://chat.example.com`: no path, query, fragment or credentials, no trailing slash); required with `auth.dpop`, which is only for a mode that reads tokens. **A proof's `htu` must be one of them followed by the request's path** (the process sits behind a proxy and cannot rebuild the public URL). `production` refuses `http://` except for `localhost`, `127.0.0.1` and `[::1]` | — | now; [ADR 0054](../../../architecture/09-architecture-decisions.md) |
| `auth.dpop.maxAgeSeconds` | 1 to 600, 60: how old a proof's `iat` may be; a proof's `jti` is remembered this long and `futureSkewSeconds` more | — | now; ADR 0054 |
| `auth.dpop.futureSkewSeconds` | 0 to 60, 5: how far ahead of the clock a proof's `iat` may be | — | now; ADR 0054 |
| `auth.browser.clientId` | the web's public OAuth client at `auth.jwt.issuer`, non-empty, no space; required with `auth.browser`, which needs a mode that reads tokens **and `auth.dpop`** (the web's tokens are bound to its key) | — | now; ADR 0054 |
| `auth.browser.scope` | scope tokens separated by single spaces, `openid email profile offline_access` | — | now; ADR 0054 |
