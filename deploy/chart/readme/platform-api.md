# The Platform API under `/v1`

Part of the [chart README](../README.md). The admin area of the web (ADR 0045) calls the Platform API on the app's own host, so there is no CORS. Off by default.

## Turn it on

```yaml
web:
  platformApiUrl: https://chat.example.com        # this chart's `host`
edge:
  platformApiUpstream: platform-api.platform.svc:8080   # its Service and port
```

The web's `/config.json` then names the address, and the edge sends `/v1/*` to that Service. A request meets the same sign-in as `/rpc`. A DPoP request goes to the platform, which verifies it. The edge drops the session cookie. It answers 404 to a `/v1` address with dot segments, encoded characters or doubled slashes. The Ingress rate limit covers `/v1` too.

## What the platform needs

In the values of its chart (`api.*`):

- `api.enabled: true`, with `api.config.oidc` naming this issuer, the audience of `auth.clientId` and the claim `agentic_roles`.
- With `auth.browser.enabled`, `api.config.auth.dpop.publicOrigins` holding `https://` and this host.
- `api.networkPolicy.from` admitting this release's edge pods (label `app.kubernetes.io/component: edge`).

People need the dashboard's `platform:` roles ([Keycloak](../../keycloak/README.md)).

## Behind an external edge

With `web.apiOrigin`, set `web.platformApiUrl` to the same origin and leave the upstream empty. That edge routes `/v1/*` to the platform and answers CORS for the web's host, or the platform does (`api.config.cors`).
