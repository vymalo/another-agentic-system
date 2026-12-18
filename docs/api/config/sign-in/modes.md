# Authentication modes

```yaml [orchestrator.yaml]
server:
  environment: production
auth:
  mode: jwt
  jwt:
    issuer: https://idp.example/realms/main
    audiences: [oauth2-proxy-client-id]
    userClaim: email                    # the default: keeps the threads that exist
    rolesClaim: realm_access.roles      # optional
```

- **`proxy_header`** (default) trusts `X-Auth-Request-Email` and `auth.devUser`: safe only behind a proxy that strips client-supplied copies. **`jwt`** validates the `Authorization: Bearer` token oauth2-proxy forwards, or a client's own token. It reads no header. By default the token is the ID token, whose `aud` is oauth2-proxy's client id. **`jwt_or_proxy_header`** takes the token when the request has one, and the header when not. A refused token is never reconsidered as the header. It serves one release of migration.
- **`internal`** authenticates nobody: every request is the one local user, `local@localhost`, with the default role. It is the mode of the [local profile](../file/local-profile.md) and of nothing else. The API refuses a request whose `Host` is not the bound address or a loopback name of its port (`421 host_not_allowed`).
- **`edge`** and **`jwt_or_edge`** read [the edge's stamp](edge-stamp.md).
- A BFF-only deployment presents the BFF's token: `userClaim: sub` and an audience that names this API (the chart's `tests/bff-only.values.yaml`, [chart README](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/readme/bff-only.md)).
