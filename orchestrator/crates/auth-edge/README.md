# orch-auth-edge

The `Authenticator` over the identity the edge in front of the orchestrator stamps on a request it verified
([ADR 0119](../../../docs/decisions/0119-the-orchestrator-trusts-the-edges-identity-stamp-from-the-edges-peers-only.md)).
It is off unless `auth.mode` is `edge` or `jwt_or_edge`.

## Where it sits

An **adapter** of the `Authenticator` port in [`orch-ports`](../ports/README.md)
([ADR 0009](../../../docs/decisions/0009-swappable-implementations-at-build-time.md)). The binary
([`orchestrator`](../../bin/orchestrator/README.md)) depends on it behind the Cargo feature `auth-edge` (on by default). It builds
`edge` with it alone, and `jwt_or_edge` as `ByCredential { bearer: JwtAuth, header: EdgeAuth }`. It depends on
[`orch-core`](../core/README.md) and [`orch-ports`](../ports/README.md).

## What it does

- `EdgeAuth::new(ranges)` reads `Credentials::edge`: `x-edge-verified`, `x-edge-sub`, `x-account-id`, `x-edge-device`,
  `x-edge-kind`, `x-edge-roles` and the address of the TCP peer. The API hands them over. It never reads the bearer token or the e-mail header.
- **A stamp is a header, so the peer decides.** It counts only when the peer is inside one of the ranges. A stamp from another
  peer, an unknown peer, no stamp and an empty list of ranges are all `AuthError::Invalid`.
- The stamp must be whole. `x-edge-verified` is `1`. `x-edge-sub` is text with no control character, not blank, at most 255
  bytes. `x-account-id`, when sent, is the same value.
- The `Principal` is the person. `user` is the subject as `UserId::new` reads it, the owner key `auth.jwt.userClaim: sub` gives.
  `subject` is the subject as sent. `client_id` is `x-edge-kind`. `roles` are the ones of `x-edge-roles` when the edge stamps it (it does not yet), else empty, so `auth.defaultRole` applies.
  A kind that is missing, or not made of letters, digits, `.`, `_` and `-`, is `Some("")`. That is the fail-closed sentinel of a
  token with no client (ADR 0087). There is no e-mail, no name and no expiry: a stream's lifetime bounds it.
- `Cidr::parse("10.42.0.0/16")` is the range type. It refuses a range that holds an address outside private (RFC 1918, RFC 6598),
  loopback and link-local space, and `0.0.0.0/0` and `::/0` with it. An IPv4 peer reported as IPv4-mapped IPv6 counts as IPv4.
- It needs nothing outside itself: it is always ready.

## Tests

```sh
cargo test -p orch-auth-edge
```

- `src/lib.rs` and `src/cidr.rs` (unit): the person, every refusal, the sentinel, the ranges.
- `tests/http.rs`: real HTTP through the identity layer of `orch-api`, served with the peer's address as the binary does.
  A stamp from a trusted peer is the person with the default role. The same stamp from another peer is a 401. So are no stamp,
  a broken stamp and an empty list. A refused token is never reconsidered as a stamp. The proxy-header mode ignores a stamp.
- `tests/config_agrees.rs`: the configuration's rule for a range and `Cidr::parse` accept the same ranges.
