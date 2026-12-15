# A2A extension: identity (v1): the lease

This page is part of [A2A extension: identity (v1)](../person-v1.md).

## The lease of the person's GitHub token

*Built 2026-12-14, the last slice of [ADR 0064](../../architecture/09-architecture-decisions.md).* A coder that must check what a person may do on GitHub asks the orchestrator for the person's token. The orchestrator hands it over for a short time, for one job, and to no one else. This route is the only place the orchestrator gives a token out. The token never appears in an event, an export, a frame or a log.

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
{"token":"<the access token>","tokenType":"bearer","expiresAt":"2026-12-14T10:15:00Z"}
```

`expiresAt` is the time of the request plus `links.github.leaseTtlSecs`. The token is good until then, because the orchestrator refreshes it first when it has less time left. After `expiresAt` the agent asks again. It may ask again for as long as its assertion is valid and the job runs. A `401` from GitHub with a token that has not expired is also a reason to ask again, once.

### Refusals

| Status | `code` | When |
|---|---|---|
| 401 | none | No lease key, or one that no agent has |
| 403 | `lease_refused` | The assertion is not accepted, the thread is unknown or another agent's, or `sub` is not the owner's for that agent |
| 409 | `job_over` | The job is not the thread's current one, or the thread is finished |
| 404 | `not_linked` | The person never linked an account, or unlinked |
| 409 | `needs_relink` | The link needs the person to authorize again, or GitHub refused the refresh |
| 503 | `provider_unavailable` | GitHub could not be reached to refresh the token. The link stays. The answer has `Retry-After` |
| 503 | `links_unavailable` or `temporarily_unavailable` | A store could not answer. The answer has `Retry-After` |

An agent that is refused must refuse the person's work. It must never fall back to another credential.

### Limits

- An agent can lease only while its assertion is valid (`person.assertionTtlSecs`, 300 by default, at most 3600). A job that outlives its assertion cannot lease again. This is the open question 1 of the pull request that built this route.
- The lease is not a record. The orchestrator keeps nothing of a lease, so it cannot list or revoke one. An unlink ends the link at once, and the next lease is `not_linked`. A token already handed out lives until `expiresAt`, and GitHub ends it with the grant.
- Asked agents (`ask:<n>`) may lease. A member of a team that runs another agent than the thread's may not.

### Configuration

[`person.agents.<id>.leaseKey`](../config/person.md) and [`links.github.leaseTtlSecs`](../config/links.md). A lease key needs `links.github`.
