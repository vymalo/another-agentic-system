---
sidebarTitle: Limit one client's rate
---

# Limit how fast one client address may call the host

The chart can render a Traefik `RateLimit` middleware on its own `Ingress`, so one client address cannot call the host faster than a token bucket allows. It is **off by default**: with the wrong address it throttles everybody together. Values and refusals: the [chart's README](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#a-limit-per-client-at-the-edge).

**Proof (2026-11-28).** Read from `templates/ingress-ratelimit.yaml`, `ingress.yaml`, `_validate.tpl`, `values.yaml` and the README; **nothing was run for this page**. `ratelimit-e2e` on kind passed on `main` on 2026-11-27 (run 45639270193). **Unverified:** the production Traefik (version, `safeNaming`, `forwardedHeaders.trustedIPs`), the address it sees behind the provider's load balancer, and the starting numbers under real traffic. Hosts with `example.com` or `my-` are placeholders.

![A client's request reaches Traefik, which takes the source from the peer or from the N-th entry from the right of X-Forwarded-For. With a token the request goes to the edge; with an empty bucket the client gets 429 with Retry-After.](rate-limit/bucket.svg)

1. [What the limit is](rate-limit/what.md), and [why it is off](rate-limit/why-off.md)
2. [Find the address, choose the depth](rate-limit/find.md), then [check Traefik](rate-limit/traefik.md)
3. [Turn it on, check it, take it off](rate-limit/enable.md)
4. [What CI proves](rate-limit/ci.md)

The orchestrator's own limit (per process, per share link; ADR 0040) stays and does not depend on the address. More database instances: [Scale the database](scale-the-database.md).
