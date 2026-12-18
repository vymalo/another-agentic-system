# The orchestrator's configuration file: The edge's stamp (1 of 4)

[All parts](../the-edge-s-stamp.md)

## Every key (continued)

### The edge's stamp

The edge in front of the orchestrator verifies a request's signature and stamps who sent it
([ADR 0119](../../../architecture/09-architecture-decisions.md), amended by [ADR 0122](../../../architecture/09-architecture-decisions.md)).
Two modes read the stamp. Both are off by default.

- **`edge`** takes the stamp and nothing else. **`jwt_or_edge`** takes the token when the request has one. A refused token is
  never reconsidered as a stamp. A request without a token is the edge's.

- **The network decides who may send one.** A stamp is a header, and anyone who can reach the port can write one. The
  process cannot tell the edge from another caller. The deployment's network policy admits only the edge's pods to
  `server.listen`. The agents call [their own listener](../the-internal-listener-the-run-routes/the-internal-listener-the-run-routes-6.md#the-agents-listener), which reads no stamp. These modes need that
  listener while the thread tools are mounted. A request with no stamp is a 401.

- **`auth.edge.trustedPeers` is gone.** The owner decided so on 2026-12-03, as a hard cutover. `auth.edge` is an unknown
  key, and a file that still has it stops the process (exit 78).
