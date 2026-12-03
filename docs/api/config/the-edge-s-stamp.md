# The orchestrator's configuration file: The edge's stamp

This page is part of [The orchestrator's configuration file](../config.md).

## Every key (continued)

### The edge's stamp

The edge in front of the orchestrator verifies a request's signature and stamps who sent it
([ADR 0119](../../architecture/09-architecture-decisions.md), amended by [ADR 0122](../../architecture/09-architecture-decisions.md)).
Two modes read the stamp. Both are off by default.

- **`edge`** takes the stamp and nothing else. **`jwt_or_edge`** takes the token when the request has one. A refused token is
  never reconsidered as a stamp. A request without a token is the edge's.
- **The network decides who may send one.** A stamp is a header, and anyone who can reach the port can write one. The
  process cannot tell the edge from another caller. The deployment's network policy admits only the edge's pods to
  `server.listen`. The agents call [their own listener](the-internal-listener-the-run-routes.md#the-agents-listener), which reads no stamp. These modes need that
  listener while the thread tools are mounted. A request with no stamp is a 401.
- **`auth.edge.trustedPeers` is gone.** The owner decided so on 2026-12-03, as a hard cutover. `auth.edge` is an unknown
  key, and a file that still has it stops the process (exit 78).
- **The person** is `x-edge-sub`, read as `auth.jwt.userClaim: sub` reads a token. `x-edge-verified` must be `1`, and
  `x-account-id`, when sent, must be the same value. `jwt_or_edge` therefore needs `userClaim: sub`.
- **Roles.** The role assertion is a platform record the edge has not built yet, so the edge stamps no roles today. Until it
  does, every person the edge verified has `auth.defaultRole` and nothing more. That role never holds `admin`, and the file is
  refused when it does. The orchestrator already reads `x-edge-roles`, a comma-separated list. When the edge stamps it, those
  roles replace the default. A list that cannot be read in full is a 401. A role the file does not name grants nothing, so the
  default applies. This depends on the edge's role-assertion work.
- **Signing clients.** `x-edge-kind` (`phone`, `desktop`, `web`) is the client of the request, so `auth.signingClients: [phone, desktop]`
  asks those clients for a signed prompt. A stamp with no usable kind counts as a signing client's.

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
