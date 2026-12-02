---
sidebarTitle: "0119 · The edge's identity stamp"
---

# ADR 0119 — The orchestrator trusts the edge's identity stamp from the edge's peers only

- **Status:** accepted (2026-12-02) by the owner, who allowed additive changes to the orchestrator for the edge route. Carries out, for the orchestrator, the decision of the edge's own records that applications reach it through the edge. Roles wait on the edge's role assertion (decision 5).

## Context

The edge's records say an application reaches the orchestrator through the edge, and the edge verifies the signature. The edge is not in this repository. Its behaviour below is *verified 2026-12-02* by reading its source. The edge removes the client's identity headers. It drops `Authorization` unless the route says otherwise. It stamps the person: `x-edge-verified: 1`, `x-edge-sub`, `x-account-id` (the same value), `x-edge-device`, `x-edge-kind`. The orchestrator read none of these. Its only proxy identity was `X-Auth-Request-Email`, which must hold an `@`, and its roles came from the token's `aud` claim. With the token dropped there were no roles and no way to say who the person is.

A stamp is a header, and any peer that reaches the port can write one. The edge strips a client's copy, but the BFF also reaches the same port today.

## Decision

1. **Two new modes of `auth.mode`, off by default.** `edge` takes the stamp. `jwt_or_edge` takes the token when the request has one and the stamp when it has not, so the callers that still send tokens keep working. A token that is refused is never reconsidered as a stamp. No other mode reads a stamp, so a client's copy is ignored there.
2. **The peer decides.** The process trusts a stamp only when the TCP peer is inside `auth.edge.trustedPeers`, a list of 1 to 64 CIDR ranges the file must give. Each range must lie inside private, loopback or link-local space (RFC 1918, RFC 6598, `127.0.0.0/8`, `fc00::/7`, `fe80::/10`, `::1`). A range with a public address, `0.0.0.0/0` and `::/0` included, stops the process at start. The listener passes the peer's address on every request (`into_make_service_with_connect_info`). A server that cannot tell the peer never trusts a stamp.
3. **Fail closed.** Each of these is a 401: no stamp, a stamp from another peer, an unknown peer, and `x-edge-verified` other than `1`. So is an `x-edge-sub` that is missing, blank, over 255 bytes or holds a control character, and an `x-account-id` that differs from it. There is no `WWW-Authenticate` challenge for the stamp.
4. **The person.** `Principal.user` is `x-edge-sub` read by `UserId::new`, the way `auth.jwt.userClaim: sub` reads a token, so one person has one owner key whichever way they come in. `jwt_or_edge` refuses a `userClaim` other than `sub` for that reason. `Principal.subject` is the subject as sent. `Principal.client_id` is `x-edge-kind`. So `auth.signingClients: [phone, desktop]` asks those clients for a signed prompt (ADR 0087). A stamp with no usable kind is `Some("")`, the fail-closed sentinel of a token with no client.
5. **Roles.** The platform's records define a role assertion. It is a CWT from the identity provider with `roles` and `device` claims. The edge is to verify it and stamp the roles. The edge's own decisions left it for later, so the edge stamps no roles today (*verified 2026-12-02* in its source). The orchestrator therefore reads roles from a header named `x-edge-roles`, comma-separated, **pending the edge's role-assertion work**. A stamp that carries it gives the person those roles. A malformed list is a 401, never fewer roles. Without the header the person has `auth.defaultRole` only. That fails closed for privileged routes: the file is refused when the default role of an edge mode holds `admin`. The header name is ours to match to the edge. If the edge picks another name, one constant changes. *Unverified:* that the platform's records and the edge agree on the name.
6. **Not a second listener.** A listener of its own for the edge would need a second router, a chart port and its own NetworkPolicy. The peer list gives the same refusal inside the process, and the gitops NetworkPolicy narrows who can reach the port at all. The list is a defence against a stamp from the wrong peer. It cannot tell the edge from another pod in the same range, which is the NetworkPolicy's job.

## Consequences

- A deployment turns it on with `auth.mode: jwt_or_edge`, `auth.edge.trustedPeers`, and `auth.defaultRole`. Nothing changes without them.
- The orchestrator now depends on the address of the TCP peer. Behind any other proxy than the edge, the peer is that proxy, and the list names it.
- `orch-auth-edge` is a new adapter crate behind the Cargo feature `auth-edge`, on by default like `auth-jwt` and `auth-header`.
- The configuration and the authenticator hold the range rule twice, because the configuration crate is pure. A test holds them equal.

## Confirmation

Four places hold it:

- `orchestrator/crates/auth-edge/tests/http.rs`: real HTTP through the identity layer. It runs a stamp from a trusted peer, a stamp from another peer, no stamp and a broken stamp. It also runs a token that decides alone and a mode that ignores the stamp.
- `orchestrator/crates/auth-edge/tests/config_agrees.rs`: the file's rule and the authenticator's accept the same ranges.
- The unit tests of `orch-auth-edge`.
- `orchestrator/crates/config/tests/config.rs`: each rule names its key.
