# Trusting the edge's stamp

Part of [Deploy to a cluster](../deploy.md), after [next](next.md).

The orchestrator reads a token only (`auth.mode: jwt`). It can instead trust the identity the platform's edge stamps. Turn the chart's own edge off and set `auth.mode`, `auth.defaultRole` and `orchestrator.agentListener.enabled` ([the stamp](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-edges-identity-stamp-adr-0119), [the agents' listener](../../api/config/the-internal-listener-the-run-routes/the-internal-listener-the-run-routes-6.md#the-agents-listener)).

A stamp is a header, so only the edge's pods may reach the API port. The NetworkPolicy does that: list only the edge's pods in `networkPolicy.callers` and the agents' pods in `networkPolicy.agentCallers`. The agents then call their own port, which reads no stamp.
