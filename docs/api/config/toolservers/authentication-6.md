# The orchestrator's configuration file: toolServers (14 of 15)

[All parts](../toolservers.md)

with DPoP on, a request with no credential is told both `Bearer realm="orchestrator"` and `DPoP algs="ES256 EdDSA"`. The edge in front must pass `Authorization` and `DPoP` through unchanged; the stream of a DPoP request ends with its token as a bearer's does.

- **Browser sign-in (`auth.browser`, ADR 0054):** the web is a public OAuth client of the issuer and signs in itself; the
  orchestrator says how, at the public route `GET /api/public/auth`, `{ "issuer": <auth.jwt.issuer>, "clientId", "scope" }`
  (no identity, the public routes' rate limit, `Cache-Control: no-store`), and answers **404** when it is absent, which is
  the web of before (the edge's cookie).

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
