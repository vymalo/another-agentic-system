# objects core, continued

Part of the [chart](../README.md), after [objects-core](objects-core.md).

| Object | What |
|---|---|
| `Deployment` web | the web's static export served by Caddy ([`web/Caddyfile`](../../../web/Caddyfile): the shells of `/threads/*` and `/s/*`, the headers and the content security policy's header half), built with `NEXT_PUBLIC_SIGN_IN_PATH=/oauth2/start` ([`web.yml`](../../../.github/workflows/web.yml)); not rendered with `web.enabled: false` ([the BFF-only shape](#the-bff-only-shape-the-web-and-the-edge-off)) |
| `Deployment` oauth2-proxy | `v7.15.5`, provider `keycloak-oidc`, auth_request mode, secrets from the environment; not rendered with `edge.enabled: false` |
