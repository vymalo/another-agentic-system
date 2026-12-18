# Identity: the answer and the renewal

Part of [the identity extension (v1)](../person-v1.md), [the lease](the-lease.md).

## The answer

`200`, `application/json`, `Cache-Control: no-store`:

```json
{"token":"<the access token>","tokenType":"bearer","expiresAt":"2026-12-14T10:15:00Z","renewal":"<the renewal handle>"}
```

`renewal` is left out when renewal is off (`links.github.leaseRenewMaxSecs` is 0). `expiresAt` is the request time plus `links.github.leaseTtlSecs`. The token is good until then.

Before `expiresAt` the agent renews. If the lease ended, it asks again with a valid assertion. A `401` from GitHub with an unexpired token is also a reason to ask again, once.

## Renewal (draft, 2026-12-15)

Owner decision amending ADR 0064. A job can outlive its assertion. A coder whose lease has not ended renews without a fresh assertion:

```text
POST {iss}/thread-tools/{threadId}/person/lease/renew
Authorization: Bearer <the agent's lease key>

{"renewal": "<the renewal handle of the last answer>"}
```

The answer is a lease answer with a new `renewal`. The body holds only `renewal` (8 KiB).

The handle is an Ed25519 JWS signed with the assertion's keys, published in the same JWKS. Its header is `{"alg":"EdDSA","typ":"lease-renewal+jwt","kid":…}`, so it is never read as an assertion. Its claims are `iss`, `sub`, `thr`, `job`, `caller`, `depth`, `ori`, `iat` and `exp`. It holds no token, login or owner. `ori` is when the chain's first lease began. `exp` is the end of its lease, with no skew.

[How renewal is checked](lease-renewal-checks.md).
