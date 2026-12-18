# Why the limit is off

Part of [Limit one client's rate](../rate-limit.md), after [what it is](what.md).

The limit is only as good as the address it counts. Two mistakes make every client share one bucket, and the end-to-end reproduces both:

- **Depth 0 behind a proxy:** the peer is the load balancer's or node's address (`externalTrafficPolicy: Cluster` hides the client's).
- **Depth 1+ with a proxy Traefik does not trust:** a peer outside the entrypoint's `forwardedHeaders.trustedIPs` has its `X-Forwarded-*` deleted before any middleware. No request then has a source. The same happens if the header has fewer entries than `sourceDepth`.

Which case your provider's ingress is cannot be told from here (open question 51), so the decision is yours.
