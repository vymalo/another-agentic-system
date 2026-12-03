# orch-auth-edge

The `Authenticator` over the identity the edge in front of the orchestrator stamps on a request it verified
([ADR 0119](../../../docs/architecture/09-architecture-decisions.md), amended by
[ADR 0122](../../../docs/architecture/09-architecture-decisions.md)).
It is off unless `auth.mode` is `edge` or `jwt_or_edge`.

## Where it sits

An **adapter** of the `Authenticator` port in [`orch-ports`](../ports/README.md)
([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)). The binary
([`orchestrator`](../../bin/orchestrator/README.md)) depends on it behind the Cargo feature `auth-edge` (on by default). It builds
`edge` with it alone, and `jwt_or_edge` as `ByCredential { bearer: JwtAuth, header: EdgeAuth }`. It depends on
[`orch-core`](../core/README.md) and [`orch-ports`](../ports/README.md).

## What it does

- `EdgeAuth::new()` reads `Credentials::edge`: `x-edge-verified`, `x-edge-sub`, `x-account-id`, `x-edge-device`,
  `x-edge-kind` and `x-edge-roles`. The API hands them over. It never reads the bearer token or the e-mail header.
- **A stamp is a header, so the network decides who may send one.** The authenticator cannot tell the edge from another
  caller and does not try. The deployment's network policy lets only the edge's pods reach the API listener. The agents
  call their own listener (`server.agentListener`), which never reads a stamp. No stamp is `AuthError::Invalid`.
- The stamp must be whole. `x-edge-verified` is `1`. `x-edge-sub` is text with no control character, not blank, at most 255
  bytes. `x-account-id`, when sent, is the same value.
- The `Principal` is the person. `user` is the subject as `UserId::new` reads it, the owner key `auth.jwt.userClaim: sub` gives.
  `subject` is the subject as sent. `client_id` is `x-edge-kind`. `roles` are the ones of `x-edge-roles` when the edge stamps it (it does not yet), else empty, so `auth.defaultRole` applies.
  A kind that is missing, or not made of letters, digits, `.`, `_` and `-`, is `Some("")`. That is the fail-closed sentinel of a
  token with no client (ADR 0087). There is no e-mail, no name and no expiry: a stream's lifetime bounds it.
- `edge_client` is the client of the request, `x-edge-kind` and `x-edge-device` read as `orch_core::EdgeClient` reads them.
  The kind is one of `phone`, `desktop`, `web` and `agent`, else absent. The device is 1 to 128 of letters, digits, `.`, `_`
  and `-`, else absent. No other authenticator sets it, so a request that did not come through the edge has none. The
  application records it with the thread and the job; the device is personal data and stays in the job's ledger.
- It needs nothing outside itself: it is always ready.

## Tests

```sh
cargo test -p orch-auth-edge
```

- `src/lib.rs` (unit): the person, every refusal, the sentinel, the client of the stamp.
- `tests/http.rs`: real HTTP through the identity layer of `orch-api`. A stamp is the person with the default role. No stamp
  and a broken stamp are a 401. A refused token is never reconsidered as a stamp. The proxy-header mode ignores a stamp.
  A thread a stamped request created answers its `clientKind` and never the device, and `/metrics` counts the kind.
