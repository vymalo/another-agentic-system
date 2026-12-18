# The BFF-only shape (the web and the edge off)

Part of the [chart](../README.md). A deployment can put its own BFF (the API its pages call) in front of the orchestrator. It then turns this chart's two public surfaces off: `web.enabled: false` and `edge.enabled: false`. Then:

- Render nothing: the web's Deployment, Service and mobile-app-links ConfigMap; the edge's Deployment, ConfigMap, Service and Ingress; oauth2-proxy and its ExternalSecret; the `web` and `oauth2-proxy` NetworkPolicies.
- The orchestrator's NetworkPolicy admits `networkPolicy.bff` (a namespace and the labels of the BFF's pods) and each entry of `networkPolicy.callers` (same shape, any name). The render needs one of the two. The chat agent and `networkPolicy.agentCallers` are admitted only if their own values say so, and on the agents' port when `orchestrator.agentListener` is on (ADR 0122).

Next: [the BFF's token and the refusals](bff-only-auth.md); [agents' port TLS and verification](agent-listener.md).
