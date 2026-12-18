# orch-auth-header

The `Authenticator` over the identity header a proxy in front of the orchestrator sets: the behaviour from before the orchestrator was an OAuth2 resource server, as one implementation of the port. It was `orch-api`'s `auth.rs`; the API now asks the port.

An adapter of the `Authenticator` port in [`orch-ports`](../ports/README.md) ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md), [ADR 0033](../../../docs/architecture/09-architecture-decisions.md)). The [binary](../../bin/orchestrator/README.md) depends on it behind feature `auth-header` (default on) for `auth.mode: proxy_header` (the default) and `jwt_or_proxy_header`. Depends on [`orch-core`](../core/README.md) and `orch-ports`; always ready, never `Unavailable`.

See: [What it does](docs/behaviour.md).
