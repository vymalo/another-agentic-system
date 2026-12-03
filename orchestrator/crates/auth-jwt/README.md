# orch-auth-jwt

The `Authenticator` over OAuth2 bearer tokens: a JWT signed by the issuer, validated here against the issuer's
keys, so that the orchestrator is an OAuth2 resource server and trusts no header a client can send. With `auth.dpop`
it also takes tokens **bound to the client's key** (DPoP, RFC 9449, [ADR 0054](../../../docs/architecture/09-architecture-decisions.md)).

## Where it sits

An **adapter** of the `Authenticator` port in [`orch-ports`](../ports/README.md)
([ADR 0009](../../../docs/architecture/09-architecture-decisions.md),
[ADR 0033](../../../docs/architecture/09-architecture-decisions.md)). Only the binary
([`orchestrator`](../../bin/orchestrator/README.md)) depends on it, behind the Cargo feature `auth-jwt` (on by
default), and builds one for `auth.mode: jwt` and `jwt_or_proxy_header`. Depends on
[`orch-core`](../core/README.md) and [`orch-ports`](../ports/README.md); the signatures are checked by
`jsonwebtoken` 11 over `aws-lc-rs`, the backend `rustls` already brings (which also hashes a DPoP proof's `ath`).

## Features

| Feature | Default | Effect |
|---|---|---|
| `testkit` | no | `testkit::TestIdp`: a token issuer on `127.0.0.1:<port>` serving its discovery document and its JWKS, with RSA 2048, P-256 and Ed25519 keys made once per process (twice: one set it publishes, one it does not until `publish_unpublished_keys()`), `mint(claims, Signing)` for the tokens the cases need (the right ones, and `alg: none`, HS256 with a public key as the secret, a key that is not published), `set_jwks_down`, `set_discovery_down`, and fetch counters; and `DpopKey` (P-256 or Ed25519: `jwk()`, `jkt()` computed from the canonical JSON, `proof(method, htu, token)`, and `header()`, `claims()` and `sign()` for the proofs that must be bad) with `TestIdp::bound_token` and `bound_claims` (`cnf.jkt`). For this crate's tests and the tests of the crates that authenticate with it (the binary's). |

## See also

[`orch-ports`](../ports/README.md), [`orch-auth-header`](../auth-header/README.md), [`orch-api`](../api/README.md).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- What it does
- Tests
