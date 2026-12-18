# The orchestrator's configuration file: The internal listener (the run routes) (9 of 19)

[All parts](../the-internal-listener-the-run-routes.md)

  The files are read once, before the port is bound: a file that cannot be used is exit 78 naming the key. The
  listener asks for no client certificate; the agents still prove themselves with the thread token. A renewed certificate takes a restart.
  The chart's `orchestrator.agentListener.tls.secretName` mounts a `kubernetes.io/tls` Secret and writes both keys and the
  `https` URL.
- **No base path.** `server.basePath` is for routes an edge shares a host for. No edge routes this port, so it serves at
  the root.
- Only a process that serves routes (`all`, `control-plane`) binds it; a worker that shares the file opens nothing.
- The chart's `orchestrator.agentListener` values turn it on, with the Service port `agents` and its own NetworkPolicy
  rule ([`deploy/chart/README.md`](../../../../deploy/chart/README.md)).
