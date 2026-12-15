# orch-surface-thread-tools

The thread-tools surface ([`thread-tools/v1`](../../../docs/api/thread-tools-v1.md)): **one MCP endpoint per thread**,
at `/thread-tools/{threadId}/mcp`, for the agent that is working on that thread. An agent whose card lists the extension
receives `{url, token, expiresAt}` in the metadata of the A2A message and calls this endpoint with the token as a bearer.
Today it serves two tools, `get_ui_catalog` (the refetch seam of [ADR 0023](../../../docs/architecture/09-architecture-decisions.md)) and `turn_output` (the agent announces its answer for the turn, [ADR 0031](../../../docs/architecture/09-architecture-decisions.md));
the tools of the MCP servers attached to the thread (the **relay**, slice 8, [below](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/crates/surface-thread-tools/README.md#the-relay)) and `ask_agent` (slice 10, [below](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/crates/surface-thread-tools/README.md#ask_agent)) are added through the provider seam below, and so is `request_upload` ([below](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/crates/surface-thread-tools/README.md#request_upload)).

`checkpoint` (`src/team.rs`, `TeamTools`, ADR 0074) is a provider too. A running member of a team asks the person to look. The tool is listed only on a team thread. Only the one member of the caller's agent that runs a turn outside a fan-out sees it. `tests/team_checkpoint.rs` holds it.

`read_thread` (`src/read.rs`, `ReadTools`, ADR 0074) is the next provider. A member of a team reads its thread, or a child thread of it, a page at a time. It may ask for a model summary instead (`include: "summary"`). The tool is read only. It is offered to the thread's addressed agent while that agent runs a member still on the team. Every result carries a `notice`: the text is data. `tests/team_read.rs` holds it.

## Where it sits

An adapter over [`orch-app`](../app/README.md)'s `App`, like every inbound surface
([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)): it depends on `App`,
[`orch-core`](../core/README.md), `orch-ports` (the `Ports` bound), [`orch-api`](../api/README.md) (the shared
`SurfaceRoutes`, problems and `is_host_authority`) and [`orch-thread-token`](../thread-token/README.md) (the token), and
on [`rmcp`](https://crates.io/crates/rmcp) 3.5 for the protocol. It is a Cargo feature of the binary
([`orchestrator`](../../bin/orchestrator/README.md), `surface-thread-tools`, on by default) and is mounted by
`ORCH_SURFACES` (name `thread-tools`). The route is a [machine route](../api/README.md): outside the identity layer, no
cookie, `X-Auth-Request-Email` never read, and **not under `/mcp`**, which belongs to
[`orch-surface-mcp`](../surface-mcp/README.md) (a path under that mount would collide with it).

## A default server's `loading`

The relay marks each tool of a server whose `toolServers[].defaultFor` names the calling agent with
`_meta["thread-tools/v1"].loading: "eager"` (the constant `LOADING_EAGER` of `relay.rs`). An agent that starts lean keeps
that server's tools in its first request and loads the other attached tools on demand
([the contract's `_meta` table](../../../docs/api/thread-tools-v1/attached-servers-and-the-relay-slice-8.md#attached-servers-and-the-relay-slice-8)).
A person's own server and the same server called by another agent say nothing. Test:
`a_default_server_says_loading_eager_for_the_agents_it_is_a_default_of` (`tests/relay.rs`).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Tests

## The lease of a GitHub token (ADR 0064, the last slice)

`ThreadToolsConfig::with_github_lease(GithubLease)` mounts `POST /thread-tools/{threadId}/person/lease` on the machine router. A coder sends its lease key (`person.agents.<id>.leaseKey`, a bearer) and the person's assertion for the job. The key names the agent, in constant time. The route checks the assertion: this orchestrator's own, inside its times, `thr` equal to the path. Then the application checks the thread, the agent, the pseudonym `sub` for the thread's owner, the job and the link (`App::lease_github_token`). It answers `{token, tokenType, expiresAt}` with `Cache-Control: no-store`, or one of the refusals of [the lease page](../../../docs/api/person-v1/the-lease.md). The token, the key and the assertion are in no log. The call into the application is `Box::pin`ned. `POST /thread-tools/{threadId}/person/lease/renew` (`renew_path`) renews a lease that has not ended. It takes the lease key and the `renewal` handle of the last answer. The handle is an Ed25519 JWS of its own `typ` (`orch_identity::RenewalClaims`). It ends with its lease and holds no token. The signature is the only check of the handle. Then the same call into the application as a lease reads the thread, agent, pseudonym, job and link again. No state is kept: an older handle lives until its own `exp`. `GithubLease::with_renewal(max)` sets how long a chain may go on (zero is off). `with_rate_per_minute(n)` sets the token bucket of each lease key, lease and renewal together. A request with no known key takes from one shared bucket. The count is kept by a `RateLimiter` of `orch-ports`: the memory of the process by default (`MemoryRateLimiter`, so each replica counts for itself), or the store `with_rate_limiter(store)` gives (Postgres or Redis, so the replicas share one count). A refused request is `429` with `Retry-After`; a store that cannot answer is `503`. `tests/renew.rs` runs the renewal and the rate limit over a real port. `tests/lease.rs` runs every case over a real port, and `tests/lease_logs.rs` looks for the token in every log line.

## The keys of `identity/v1` (ADR 0064, slice 2)

`ThreadToolsConfig::with_identity_jwks` mounts `GET /identity/v1/jwks.json` on the machine router: no token, a `Host` that must be on the allowed list (else `421`), `Cache-Control: public, max-age=300` and `application/jwk-set+json`. Without the call the route does not exist. `tests/jwks.rs` runs it.
