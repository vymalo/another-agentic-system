# The orchestrator's configuration file: toolServers (9 of 15)

[All parts](../toolservers.md)

### Authentication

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

A deployment whose own BFF authenticates to the orchestrator presents the BFF's token rather than oauth2-proxy's ID token: it
sets `userClaim: sub` — the person is the token's subject — and an audience that names this API, for example
`audiences: [orchestrator]`. The claim is read exactly as above: `sub` must be text that is not blank and has no control
character. The chart's `tests/bff-only.values.yaml` is such a deployment ([`deploy/chart/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/readme/bff-only.md)).
