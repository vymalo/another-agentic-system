# The edge's stamp

The edge in front of the orchestrator verifies a request's signature and stamps who sent it ([ADR 0119](../../../architecture/09-architecture-decisions.md), amended by [ADR 0122](../../../architecture/09-architecture-decisions.md)). Two modes read the stamp, both off by default. **`edge`** takes the stamp and nothing else. **`jwt_or_edge`** takes the token when the request has one, else the stamp. A refused token is never reconsidered as a stamp. A request with no stamp is a 401.

- **The network decides who may send one.** A stamp is a header anyone who reaches the port can write. The deployment's network policy admits only the edge's pods to `server.listen`. The agents call [their own listener](../listeners/agents-listener.md), which reads no stamp, and these modes need that listener while the thread tools are mounted.
- **`auth.edge.trustedPeers` is gone** (the owner, 2026-12-03, a hard cutover). `auth.edge` is an unknown key and a file that has it stops the process (exit 78).
- **The person** is `x-edge-sub`, read as `auth.jwt.userClaim: sub` reads a token. `x-edge-verified` must be `1`, and `x-account-id`, when sent, must equal it. So `jwt_or_edge` needs `userClaim: sub`.
