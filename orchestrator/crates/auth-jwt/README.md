# orch-auth-jwt

The `Authenticator` over OAuth2 bearer tokens. A JWT signed by the issuer, validated against the issuer's keys. So the orchestrator is an OAuth2 resource server and trusts no header a client can send. With `auth.dpop` it also takes tokens bound to the client's key (DPoP, RFC 9449, [ADR 0054](../../../docs/architecture/09-architecture-decisions.md)).

An adapter of the `Authenticator` port in [`orch-ports`](../ports/README.md) ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md), [ADR 0033](../../../docs/architecture/09-architecture-decisions.md)). Only the [binary](../../bin/orchestrator/README.md) depends on it, behind feature `auth-jwt` (default on), for `auth.mode: jwt` and `jwt_or_proxy_header`. Depends on [`orch-core`](../core/README.md) and `orch-ports`; signatures are checked by `jsonwebtoken` 11 over `aws-lc-rs`, the backend `rustls` already brings (which also hashes a DPoP proof's `ath`). See also [`orch-auth-header`](../auth-header/README.md).

See: [The `testkit` feature](docs/testkit.md).
