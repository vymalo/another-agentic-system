# The agents' listener: rules and TLS

- **Required** with `auth.mode` `edge` or `jwt_or_edge` while `thread-tools` is mounted or `modelRelay` is set (exit 78 naming `server.agentListener`). Refused with neither.
- **TLS.** Give the listener a certificate and its key, and the agents an `https` URL whose issuer they trust:

```yaml [orchestrator.yaml]
server:
  agentListener:
    tls: { certFile: /run/secrets/agent-tls/tls.crt, keyFile: /run/secrets/agent-tls/tls.key }
threadTools:
  url: https://orchestrator.platform.svc:8082
  allowedHosts: ["orchestrator.platform.svc:8082"]
```

- The files are read once before the port is bound; one that cannot be used is exit 78 naming the key. The listener asks for no client certificate; agents still prove themselves with the thread token. The chart's `orchestrator.agentListener.tls.secretName` mounts a `kubernetes.io/tls` Secret and writes both keys and the `https` URL.
- **No base path:** no edge routes this port, so it serves at the root.
- Only a process that serves routes (`all`, `control-plane`) binds it.
- The chart's `orchestrator.agentListener` values turn it on, with the Service port `agents` and its own NetworkPolicy rule ([chart README](../../../../deploy/chart/README.md)).
