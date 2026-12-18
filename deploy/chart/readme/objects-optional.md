# Optional objects and policies

Part of the [chart](../README.md). ADR 0041 is the decision.

| Object | What |
|---|---|
| `Deployment` + `Service` websearch, `ExternalSecret`, `NetworkPolicy` | **off by default** (`webSearch.enabled`): our search pod, `dev/searxng-mcp` on Brave; uid 1000, read-only root; probes `/healthz`; a fourth ExternalSecret and a sixth NetworkPolicy when on |
| `NetworkPolicy` ×5 | ingress to each pod only from the pods that need it; egress open (the search pod's is closed: DNS and the public internet). Four with `web.enabled: false` (the web's goes), three with `edge.enabled: false` (the edge's and oauth2-proxy's go), and the orchestrator's admits `networkPolicy.bff` and `networkPolicy.callers` ([the BFF-only shape](#the-bff-only-shape-the-web-and-the-edge-off)) |
| `Ingress` + `Deployment` + `Service` + `ConfigMap` files, `NetworkPolicy` | **off by default** (`rustfs.ingress.enabled`, needs `rustfs.enabled`): the public files host of RustFS, a Traefik `Ingress` with TLS in front of a small Caddy proxy (the edge's image) in front of the RustFS Service; uid 65532, read-only root, TCP probes; the proxy routes the artifact keys of the bucket and nothing else; in from the ingress controller's namespace, out to DNS and RustFS |
