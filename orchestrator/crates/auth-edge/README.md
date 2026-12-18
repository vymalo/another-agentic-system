# orch-auth-edge

The `Authenticator` over the identity the edge in front of the orchestrator stamps on a request it verified ([ADR 0119](../../../docs/architecture/09-architecture-decisions.md), amended by [ADR 0122](../../../docs/architecture/09-architecture-decisions.md)). Off unless `auth.mode` is `edge` or `jwt_or_edge`.

An adapter of the `Authenticator` port in [`orch-ports`](../ports/README.md) ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)). The [binary](../../bin/orchestrator/README.md) depends on it behind feature `auth-edge` (default on); `edge` uses it alone, `jwt_or_edge` as `ByCredential { bearer: JwtAuth, header: EdgeAuth }`. It depends on [`orch-core`](../core/README.md) and `orch-ports`, and needs nothing else: always ready.

Next: [What the stamp gives](docs/stamp.md).
