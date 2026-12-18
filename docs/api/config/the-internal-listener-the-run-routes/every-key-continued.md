# The orchestrator's configuration file: The internal listener (the run routes) (1 of 19)

[All parts](../the-internal-listener-the-run-routes.md)

## Every key (continued)

### The internal listener (the run routes)

*Built 2026-11-24 (ADR 0084 decision 5, card ANR-578).* The credential broker's run routes are the orchestrator's binding of a run
and the injector's lease of the deployment's model key for it. They are served on **their own port** and nothing else is: no
surface, no `/healthz`, no resource API, and no Ingress or edge route names it. Only a process that serves routes (`all`,
`control-plane`) binds it; a worker that shares the file reads and checks the section and opens nothing.

```yaml [orchestrator.yaml]
server:
  listen: 0.0.0.0:8080
  internal:
    listen: 0.0.0.0:8081
    token: { file: /run/secrets/orchestrator/internal-token }
    agents:
      coder: { file: /run/secrets/orchestrator/internal-agent-coder-token }
    meter: { file: /run/secrets/orchestrator/internal-meter-token }   # only with auth.jwt.userClaim: sub
```
