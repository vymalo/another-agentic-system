# API catalogue: where it is served

Part of [the API catalogue](../api-catalog.md).

| Item | Value |
|---|---|
| Process | Every process that serves the resource API (role `all`, the control plane). A worker-only process serves `/healthz`, `/readyz` and `/metrics` only. |
| Listener | `server.listen`. Beside the identity layer, never under it, behind the public routes' rate limit under a key of its own. |
| Code | `orch-api` (`catalog.rs`) writes the document and mounts the route; `orch-config` defines the section; the binary builds it at start. |
| Edge | The chart's edge and `dev/Caddyfile` do not route it yet, so a client reaches it on the orchestrator's own listener only. The route must be `GET` and `HEAD`, with no sign-in and `Authorization` dropped, as the OAuth callback's is. |

The default status link is `/healthz`, which answers from the process and asks nothing of the database.
