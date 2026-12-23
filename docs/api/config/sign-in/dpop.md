# DPoP and browser sign-in

| Key | Type, default | Meaning |
|---|---|---|
| `auth.dpop.publicOrigins` | at least one `http(s)` origin (`https://chat.example.com`: no path, query, fragment, credentials or trailing slash); required with `auth.dpop`, only for a mode that reads tokens | **A proof's `htu` must be one of them followed by the request's path** (the process sits behind a proxy and cannot rebuild the public URL). `production` refuses `http://` except `localhost`, `127.0.0.1`, `[::1]` |
| `auth.dpop.maxAgeSeconds` | 1 to 600, `60` | how old a proof's `iat` may be; a proof's `jti` is remembered this long, `futureSkewSeconds` more and one second |
| `auth.dpop.futureSkewSeconds` | 0 to 60, `5` | how far ahead of the clock a proof's `iat` may be |
| `auth.browser.clientId` | the web's public OAuth client at `auth.jwt.issuer`, non-empty, no space; required with `auth.browser`, which needs a token mode **and `auth.dpop`** (the web's tokens are bound to its key) | |
| `auth.browser.scope` | scope tokens separated by single spaces; `openid email profile offline_access` | |

```yaml [orchestrator.yaml]
auth:
  mode: jwt
  jwt: { issuer: https://idp.example/realms/main, audiences: [another-agentic], rolesClaim: agentic_roles }
  dpop:
    publicOrigins: [https://chat.example.com]
    maxAgeSeconds: 60                   # the default
    futureSkewSeconds: 5                # the default
  browser:
    clientId: another-agentic-web
    scope: openid email profile offline_access   # the default
```
