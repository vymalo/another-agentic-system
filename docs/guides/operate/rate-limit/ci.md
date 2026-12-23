# What CI proves

Part of [Limit one client's rate](../rate-limit.md).

`cargo xtask chart render-check` holds the render. Off: nothing. On: the `Middleware` with the numbers, and the annotation naming it in the release's namespace, ours before the deployer's. The deployer's other annotations are kept, and every refusal is checked (each check was broken once on purpose). `deploy.yml` validates the `Middleware` against the vendored CRD schema.

[`ratelimit-e2e`](../../../../.github/workflows/ratelimit-e2e.yml) runs a real Traefik on kind (the chart pinned by version and SHA-256). It uses the chart's `Ingress` and `Middleware`, a pinned whoami and three client pods. It asserts:

- limit off: all 200;
- depth 0: one client refused while another is served;
- depth 1: two forwarded addresses from one pod are two clients; one address from two pods is one;
- a forged header at depth 0 is not the source;
- a Traefik that does not trust the pods gives everybody one bucket.

**Not proven:** the production Traefik and what `X-Forwarded-For` holds behind its load balancer (open question 51). Also the numbers under real traffic, two Traefik replicas, and TLS through cert-manager (the scenario's certificate is self-signed). An SSE stream was read in Traefik's source, not run.
