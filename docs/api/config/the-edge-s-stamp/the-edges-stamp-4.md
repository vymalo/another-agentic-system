# The orchestrator's configuration file: The edge's stamp (4 of 4)

[All parts](../the-edge-s-stamp.md)

```yaml [orchestrator.yaml]
auth:
  mode: jwt_or_edge
  jwt:
    issuer: https://idp.example/realms/main
    audiences: [orchestrator]
    userClaim: sub
  roles:
    orchestrator: { permissions: [agent.read, agent.invoke, thread.read, thread.write, thread.delete, artifact.read], scope: own, agents: ["*"] }
  defaultRole: orchestrator
```
