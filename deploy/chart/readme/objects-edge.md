# The edge and the ingress

Part of the [chart](../README.md). ADR 0041 is the decision.

| Object | What |
|---|---|
| `Deployment` edge + `ConfigMap` | Caddy 2.11.4, [`files/Caddyfile`](../files/Caddyfile), `NET_BIND_SERVICE` added to the dropped capabilities; not rendered with `edge.enabled: false` |
| `Ingress` | Traefik, host `host`, TLS from the `cert-manager` issuer `ingress.clusterIssuer`; not rendered with `edge.enabled: false` |
| `Middleware` (Traefik) | **off by default** (`ingress.rateLimit.enabled`): a limit per client address on that Ingress, a `RateLimit` the Ingress names in `traefik.ingress.kubernetes.io/router.middlewares` |
| `PrometheusRule` (Prometheus Operator) | **off by default** (`alerts.enabled`): example alert rules for running out of dispatcher slots, outbox age, pool connections, the orchestrator's own time per event (`alerts.hopEvent`, ADR 0127) and, by a second switch, the run-pod quota |
| `Cluster` (CNPG) | **one**, `another-agentic-db`: the orchestrator's database (its connection string is the `uri` key of `another-agentic-db-app`) and, beside it, a role and a database per agent |
