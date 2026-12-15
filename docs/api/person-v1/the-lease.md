# A2A extension: identity (v1): the lease

This page is part of [A2A extension: identity (v1)](../person-v1.md).

## The lease of the person's GitHub token

*Built 2026-12-14, the last slice of [ADR 0064](../../architecture/09-architecture-decisions.md).* A coder that must check what a person may do on GitHub asks the orchestrator for the person's token. The orchestrator hands it over for a short time, for one job, and to no one else. A lease is renewed with a handle it carries, up to a limit. This route is the only place the orchestrator gives a token out. The token never appears in an event, an export, a frame or a log.

The coder's side (the access check, ADR 0072) is not built yet. This page is the wire it will use.

### Who holds what

| Part | Holds |
|---|---|
| **Orchestrator** | The person's sealed tokens, the signing keys of the assertion and one **lease key** for each agent that may lease (`person.agents.<id>.leaseKey`). |
| **Agent** | Its own lease key, and the person's assertion that came with the message of the job. |

The lease key names the agent. Nothing in the request does. Two agents never share a key, and a key is never the same as another secret of the file.

### The request

```text
POST {iss}/thread-tools/{threadId}/person/lease
Authorization: Bearer <the agent's lease key>
Content-Type: application/json

{"assertion": "<the assertion of the message of the job>"}
```

`{iss}` is `person.issuer`, and `{threadId}` is the thread of the job. The route is on the thread-tools surface, beside the MCP endpoint, and it is the path ADR 0064 names for this slice. The `Host` header must be one that surface accepts, else the answer is `421`. The body is at most 8 KiB and holds the one member `assertion`. A body with another member, or none, is `400`. Another media type is `415`, and a larger body is `413`.

### The checks

The orchestrator checks in this order. It reads nothing of the person until the check before has passed.

1. The bearer key is one of the lease keys. Every key is compared, in constant time. No key, or an unknown one, is `401` with `WWW-Authenticate: Bearer error="invalid_token"`.
2. The assertion is one this orchestrator signed, for its own issuer, and inside its times (the same skew as every assertion, 30 seconds). Its `thr` is the `{threadId}` of the path. The orchestrator does not check `aud`. The next step binds the assertion to the agent in a stronger way.
3. The thread exists. The agent of the key is the agent of the thread (`caller: main`). Or it is an agent of the job's asks, at that depth (`caller: ask:<n>`).
4. `sub` is the pseudonym the orchestrator derives for that agent and the thread's **owner**. The owner comes from the thread, never from the request. An assertion minted for another agent, or for another person, fails here.
5. The job `job` is the current job of the thread, and the thread is not finished.
6. The person has a link, it is `linked`, and the token can be used. The orchestrator refreshes the token first when it would end within the lease.

Steps 2, 3 and 4 give one answer, `lease_refused`, so that a caller learns nothing about whose thread it asked for.

### The answer

`200`, `application/json`, `Cache-Control: no-store`:

```json
{"token":"<the access token>","tokenType":"bearer","expiresAt":"2026-12-14T10:15:00Z","renewal":"<the renewal handle>"}
```

`renewal` is left out when renewal is off (`links.github.leaseRenewMaxSecs` is 0).

`expiresAt` is the time of the request plus `links.github.leaseTtlSecs`. The token is good until then, because the orchestrator refreshes it first when it has less time left. Before `expiresAt` the agent renews (next section). If it let the lease end, it asks again with an assertion that is still valid. A `401` from GitHub with a token that has not expired is also a reason to ask again, once.

### Renewal

*Draft, 2026-12-15 (owner decision of the same day; amends [ADR 0064](../../architecture/09-architecture-decisions.md)).* A job can outlive its assertion. A coder that holds a lease that has not ended renews it without a fresh assertion:

```text
POST {iss}/thread-tools/{threadId}/person/lease/renew
Authorization: Bearer <the agent's lease key>
Content-Type: application/json

{"renewal": "<the renewal handle of the last answer>"}
```

The answer is the answer of a lease, with a new `renewal`. The body is at most 8 KiB and holds the one member `renewal`.

The handle is an Ed25519 JWS signed with the keys of the assertion and published in the same JWKS. Its header is `{"alg":"EdDSA","typ":"lease-renewal+jwt","kid":…}`, so it is never read as an assertion, nor an assertion as a handle. Its claims are `iss`, `sub`, `thr`, `job`, `caller`, `depth`, `ori`, `iat` and `exp`. `sub` is the person's pseudonym for the agent, as in the assertion. `ori` is when the first lease of the chain began. It holds no token, no login and no owner. Its `exp` is the end of the lease it came with, with no skew: a handle is no good at the second its lease ends.

The orchestrator checks, in order:

1. The rate limit and the lease key, as for a lease.
2. The handle: its form, signature, `iss` and times, and `renewal` is on. The `thr` is the `{threadId}` of the path. `ori` is no more than `links.github.leaseRenewMaxSecs` ago.
3. Every check of a lease that does not need the assertion, made again from the store. The thread is the agent's, or the ask is at that depth. `sub` is the pseudonym of that agent and the thread's **owner**. The job is the thread's current one, and the thread is not finished. The link is `linked`, and the token can be used.

Steps 2 and 3 are one answer, `403 lease_refused`, for every handle that is not accepted. An agent that is refused with `403` falls back to a lease with an assertion, when it still holds a valid one. `409 job_over`, `404 not_linked`, `409 needs_relink` and `503` are as for a lease.

The handle **rotates**: each answer carries a new one, with the same `ori`. The orchestrator keeps no record of a handle, so an older handle is good until its own `exp` (at most one lease). A chain of renewals ends `links.github.leaseRenewMaxSecs` after the first lease (default 4 hours), when the job ends, or when the person unlinks.

### Rate limit

*Draft, 2026-12-15.* Each lease key may make `links.github.leaseRatePerMinute` requests a minute, a lease and a renewal together (default 30; a token bucket with that burst). The next request is `429`, `code` `rate_limited`, with `Retry-After` in whole seconds, and nothing of the person is read. A request that presents no known key takes from one bucket shared by all such requests, of the same size. It answers `401` until the bucket is empty, then `429`. This slows guessing and cannot use up the requests of a real key. Where the count is kept is `links.github.leaseRateLimit.backend`: `memory` (the default; each replica counts for itself), `postgres` or `redis` (the replicas share one count). A store that cannot answer is `503` with `Retry-After`, never an allowance.

### Refusals

| Status | `code` | When |
|---|---|---|
| 401 | none | No lease key, or one that no agent has |
| 429 | `rate_limited` | The key made more than `links.github.leaseRatePerMinute` requests in the last minute. The answer has `Retry-After` |
| 403 | `lease_refused` | The assertion (or, for a renewal, the handle) is not accepted, the thread is unknown or another agent's, or `sub` is not the owner's for that agent |
| 409 | `job_over` | The job is not the thread's current one, or the thread is finished |
| 404 | `not_linked` | The person never linked an account, or unlinked |
| 409 | `needs_relink` | The link needs the person to authorize again, or GitHub refused the refresh |
| 503 | `provider_unavailable` | GitHub could not be reached to refresh the token. The link stays. The answer has `Retry-After` |
| 503 | `links_unavailable` or `temporarily_unavailable` | A store could not answer. The answer has `Retry-After` |

An agent that is refused must refuse the person's work. It must never fall back to another credential.

### Limits

- A lease with an assertion needs an assertion that is still valid (`person.assertionTtlSecs`, 300 by default, at most 3600). A job that outlives it renews instead, while each lease has not ended, for up to `links.github.leaseRenewMaxSecs`. A coder that lets a lease end after its assertion ended cannot lease again.
- The lease is not a record. The orchestrator keeps nothing of a lease, so it cannot list or revoke one. An unlink ends the link at once, and the next lease is `not_linked`. A token already handed out lives until `expiresAt`, and GitHub ends it with the grant.
- Asked agents (`ask:<n>`) may lease. A member of a team that runs another agent than the thread's may not.

### Configuration

[`person.agents.<id>.leaseKey`](../config/person.md) and [`links.github.leaseTtlSecs`](../config/links.md), [`links.github.leaseRenewMaxSecs`](../config/links.md) and [`links.github.leaseRatePerMinute`](../config/links.md) and [`links.github.leaseRateLimit`](../config/links.md). A lease key needs `links.github`.
