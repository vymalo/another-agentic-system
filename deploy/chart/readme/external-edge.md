# The web behind an external edge

Part of the [chart](../README.md). A deployment can serve this chart's web on its own host. It then puts the API behind an edge of its own, which checks the person's token and stamps the request. Set:

- `edge.enabled: false`, `ingress.enabled: false`, `web.enabled: true`;
- `web.apiOrigin`: that edge's origin, such as `https://api.example.com`;
- `auth.mode: jwt_or_edge` or `edge`: the orchestrator reads that edge's stamp;
- `auth.browser.enabled: true`: the page signs in itself with DPoP-bound tokens, as it has no cookie on the API's origin (ADR 0054);
- `networkPolicy.webCallers`: namespace and pod labels of the gateway serving the web's host.

Next: [what the chart then does](external-edge-effects.md).
