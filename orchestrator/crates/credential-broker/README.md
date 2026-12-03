# orch-credential-broker

The one implementation of `orch_ports::CredentialBroker` ([ADR 0046](../../../docs/architecture/09-architecture-decisions.md),
the amendment of 2026-10-11): it keeps the credentials of a person's own MCP servers in a `SecretStore`, runs the OAuth
work (discovery, PKCE `S256`, the `resource` parameter, client registration, refresh), and lends a short, fresh
`CredentialLease` for one call. It is generic over the two ports it is composed with, `S: SecretStore` and
`D: UserToolServerStore`, and reads a clock (`C: Clock`, `SystemClock` by default). It builds the HTTP client it
needs itself, and **every URL that client fetches goes through the egress guard** (`orch_ports::EgressPolicy`).

**Wired into the binary since slice 4a** (the composition root builds a `Broker<PgSecretStore, PgUserToolServers>` when
`userToolServers.enabled` and the file has a `secrets` section, with the egress policy, the system clock, and `BrokerConfig` from
`userToolServers.oauth.clientName` and `clientMetadataUrl`; with no `secrets` section the root puts `orch_ports::NoBroker` in its place,
which refuses every call). **Used by the authorize route and the OAuth callback since slice 4c** (`begin_oauth`, `complete_oauth`, `revoke`; the API keeps the `state` it is given in `orch_ports::PendingAuthorizations`, which the broker knows nothing of, so the callback can find the person from the `state` alone); **no relay uses it yet**: the relay's lease is slice 5. No
configuration, environment variable or feature here: the crate takes what the binary gives it, and the lease and flow lifetimes, the
timeouts and the response size keep their defaults (no configuration key tunes them).

## API

```rust
let broker = Broker::builder(secrets, definitions, egress_policy)   // S, D, EgressPolicy
    .clock(clock)                       // default SystemClock
    .config(BrokerConfig::default())    // default as below
    .lookup(SystemLookup)               // default; how a name becomes addresses
    .build()?;                          // Result<Broker<S, D, C>, BuildError>
```

| Item | What |
|---|---|
| `Broker<S, D, C>` | Implements `CredentialBroker` and the marker `orch_ports::KeepsCredentials` (a broker that keeps credentials, which the bundle's `UserTools::full` asks for and `NoBroker` does not have; `tests/conformance.rs` checks it). In the service it is the only holder of the sealed secret store: the bundle of people's servers has none to give. `Clone` is cheap and shares the single-flight table (one process); build another with `Broker::builder` for another replica. `Debug` prints nothing of what it holds. |
| `BrokerBuilder` | `clock`, `config`, `lookup`, `build`. |
| `BrokerConfig` | `with_client_name`, `with_client_metadata_url`, `with_refresh_margin`, `with_lease_ttl`, `with_flow_ttl`, `with_timeouts`, `with_max_response_bytes`; checked by `build`: every duration is above zero and at most its bound (`MAX_LEASE_TTL`, `MAX_FLOW_TTL`, `MAX_REFRESH_MARGIN`, `MAX_TIMEOUT`), the response size is in `1..=MAX_RESPONSE_BYTES`, the document URL is at most 2 KiB (`BuildError::Config`, `BuildError::ClientMetadataUrl`). |
| `HostLookup`, `LookupFuture`, `SystemLookup` | How a host name becomes addresses. The default asks the operating system. Whatever answers, the guard judges the addresses and the connection is made to those alone. `HostLookup` and `LookupFuture` are `orch-ports`' (shared with `orch-tools-mcp`, with the verdict `judge_lookup`); the resolver hook cuts a lookup that does not answer within `LOOKUP_TIMEOUT` (5 s, below the connect timeout), though the thread `getaddrinfo` runs on is not cancelled. |
| `egress_refusal(&CredentialError)` | The `EgressRefusal` behind an `Unavailable` error, if the guard is why, found in the error's chain. The API maps it to `UnavailableReason::EgressRefused` and shows a person `public_reason()`, never `rule()` ([ADR 0046](../../../docs/architecture/09-architecture-decisions.md), departure 17). |
| `BuildError` | `Config`, `ClientMetadataUrl`, `Http`. |

| Setting | Default | Meaning |
|---|---|---|
| refresh margin | 30 s (at most 10 min) | An access token with less than this to live is refreshed at `lease`. |
| lease TTL | 300 s (at most 1 h) | The longest a lease lasts (it ends sooner when the access token does). |
| flow TTL | 600 s (at most 1 h) | How long an authorization that has begun may take: `OAuthStart::expires_at`. |
| request / connect timeout | 10 s / 5 s (each at most 60 s) | One request to an authorization server, and the connection. A refresh's claim lasts one request timeout and 10 s. |
| max response bytes | 64 KiB (at most 1 MiB) | Metadata, a token, a registration; a longer response is refused. |
| client name | `another-agentic-system` | The `client_name` of a client registered dynamically. |
| client metadata URL | none | The `https` URL (with a path) of the orchestrator's Client ID Metadata Document, which the orchestrator serves; without it that step of the registration order is skipped. |

## Run leases (ADR 0084)

**The orchestrator's side** is `RunBindingClient` (`src/run_client.rs`), implementing the
`RunBindings` port of `orch-ports`: `bind` sends `POST /internal/runs` with `{run, agent, person,
model?, expiresAt}` (camelCase, RFC 3339) and `unbind` sends `DELETE /internal/runs/{run}` (the id
percent-encoded, so a slash cannot address another route). Both present
`Authorization: Bearer <orchestrator token>` and expect `204`; `409` is
`RunBindingError::Conflict`, any other status `Refused(u16)`, and a connection that does not answer
`Unreachable`. The client follows no redirect, times out (5 s by default), reads nothing of the
answer, and its `Debug` shows the base URL and never the token. It deliberately **does not** go
through the egress guard: the broker is ours, on the cluster's internal listener, named by
configuration. A deployment with no broker uses `NoRunBindings`, which accepts every call and does
nothing. The address must be an `http(s)` URL with a host and no query, fragment or user
information (`BuildError::BrokerUrl`).

**Called by the dispatcher since ANR-417.** `orch-app`'s `Dispatcher` binds a run the moment its
stream first names the A2A task id (the person, the agent, no model endpoint, and `expiresAt` 24 h,
the cap above) and unbinds it once the thread is `done`, `failed` or `cancelled`, idempotently. The
binary builds the client when `RUN_BINDING_URL` is set (`RUN_BINDING_TOKEN`, `RUN_BINDING_TIMEOUT_SECS`),
and puts `NoRunBindings` in its place when it is not.

The broker's first part (B1): the orchestrator binds a run as soon as it knows the run's id (the
first frame of the delegation's stream), and the injector leases
the run's model credential for 30 s, on the broker's **internal listener only**. `src/run_leases.rs`
is the port implementation (`RunLeases`, with its conformance cases in `orch-ports`), and
`src/routes.rs` is the HTTP surface:

| Route | Caller | Answer |
|---|---|---|
| `POST /internal/runs` | the orchestrator | `204`; `409 run_already_bound` for a different binding of the same run (the same binding is idempotent), and the deadline is capped at 24 h |
| `DELETE /internal/runs/{run}` | the orchestrator | `204`, idempotent, and a no-op for a run that was never bound |
| `GET /internal/runs/{run}/lease` | the orchestrator; the injector, and the model gateway (`SharedTokens::with_gateway`), **only with the run's thread token** in `X-Thread-Token` (`THREAD_TOKEN_HEADER`) — **never an agent, its own run included** | `200 {"token", "accountId", "expiresAt"}` (`accountId` is an `orch_core::AccountId`: the person's `UserId`, the `sub` trimmed and lower-cased, of the platform's closed alphabet `[A-Za-z0-9._:/-]{1,128}` and never an e-mail address ([ADR 0108](../../../docs/architecture/09-architecture-decisions.md)), beside the key, so the injector knows whose call it is; never logged, never in a refusal or an error, never in a message to an agent), `Cache-Control: no-store`; at most 30 s and never past the binding's; **`422 account_not_opaque`** when the person is not an account id (an e-mail address) |
| `GET /internal/runs/{run}/account` | **the operator's meter identity alone** (`SharedTokens::with_meter`) | `200 {"accountId"}` (the same `AccountId` as in the lease; never logged), `Cache-Control: no-store`; `404 run_not_bound` for an unknown run, for a run that **ended more than the tombstone bound ago** (24 hours, `RunLeaseBroker::with_tombstone_retention`; zero where no meter is configured) and for every other caller (the orchestrator, the injector, any agent), so the answer never says whether a run exists; **`422 account_not_opaque`** for an e-mail person. It holds no credential, so a binding past its deadline, and an ended run within the bound, still answer (a pod may outlive the lease); a run that ended is answered **to the meter only** and is never leased. The meter is refused the lease, binding and unbinding |

**The account is the identity provider's `sub`** ([ADR 0108](../../../docs/architecture/09-architecture-decisions.md), 2026-11-27): `accountId`, in the lease and in the meter's answer, is an `orch_core::AccountId` (`[A-Za-z0-9._:/-]{1,128}`, never an e-mail address), so a run whose person is not one is `422 account_not_opaque` and nothing of the person is in the answer; `RunLeaseBroker::with_tombstone_retention` bounds the tombstone (default `ACCOUNT_TOMBSTONE`, 24 hours): `DELETE /internal/runs/{run}` marks the binding ended (`RunBindingStore::end`, which also sweeps the tombstones past the bound) and only the account route reads it afterwards; a lease is never lent after the end.

**BREAKING for an implementer of `RunLeases` / `RunBindingStore` (ADR 0108):** `account` returns `AccountId`, `delete` is `end(run, ended_at, sweep_before)`, `person_of` is new, `RunLeaseError::AccountNotOpaque` is new, and `run_leases_conformance!` takes a second maker built with a bound of zero. `SharedTokens` compares the digests in constant time (`subtle`). An ended run is not rebound to another agent or person: the bind is `409 run_already_bound` and the tombstone is dropped.

Refusals are the ruled slugs with a `{"code"}` body: `run_not_bound` (`404`), `lease_expired`
(`410`), `account_not_opaque` (`422`), `unavailable` (`503`); the door answers `401 unauthenticated` (`WWW-Authenticate: Bearer`)
and `403 not_allowed` (an agent binding or unbinding). A `422 invalid_binding` covers a body that is
not JSON, names an id over 256 characters, or carries a deadline that is not RFC 3339. **The run id
alone is never enough**: the caller comes from `RunCallerAuth`, and a caller that is neither the
orchestrator nor the injector gets `run_not_bound`, so the answer never says whether a run exists.
An **agent is refused its own run's lease** too (ADR 0084 decision 2, amended 2026-11-24): the
binding names the agent, it does not authorise it, so a reachable agent holds no key. The lease value and the `accountId` beside it are
written to the response and to nothing else — no log line, no error, no `Debug` holds either.

`SharedTokens` is today's `RunCallerAuth`. It holds one bearer token for the orchestrator and one for the injector (`with_injector`, the file's `server.internal.injector`).
It holds one for the operator's meter (`with_meter`) and one per agent.
The deployment's configuration gives them, and they are compared by SHA-256 digest.
**The thread token (ADR 0084, amended 2026-12-03).** A binding names its thread (`RunBinding::thread`, the bind body's
`thread`; a different thread for a bound run is `409 run_already_bound`). The injector and the gateway forward a run id the agent
chose. So `router(leases, auth, threads)` verifies the agent's `thread-tools/v1` token with the orchestrator's thread-tools keys.
It passes the token's thread and agent (`orch_ports::ThreadPass`) to `RunLeases::lease` and `RunLeases::payer`. Those answer
only when both are the binding's (`orch_ports::admit_pass`). No header is `401 thread_token_required`; a token that does not verify, or
no keys, is `401 thread_token_invalid`; another thread or agent is `403 thread_mismatch`. The gateway is answered
`{"accountId", "expiresAt"}` (`RunLeases::payer`), never the key. Postgres keeps the thread in `run_leases.thread` (migration
`0047`); a row without one is never lent again. **BREAKING for an implementer of `RunLeases`:** `lease` takes the pass, and
`payer` is new.

The meter's token reads an account and nothing else. The injector's token reads a lease and does nothing else: binding or unbinding with it is `403 not_allowed`, as it is for an agent.
S9 replaces it with a TokenReview of the service-account token, or mTLS (ADR 0084 decision 5). The routes do not change.
There is **no entry in `docs/api/chat-api.yaml`**.
`tests/run_routes.rs` holds that, the README's table, the wrong-caller and cross-run refusals, the deleted and expired cases, the lease bound, the conflict and the door's refusals.

**The binary serves them** (card ANR-578): when the configuration's `server.internal` is set and the
process serves routes, `boot` binds that listener and mounts `orch_credential_broker::router` on it —
`RunLeaseBroker::new(PgRunBindings, ConfiguredCredentials)` as the leases and `SharedTokens` as the
door — the three routes and **nothing else**, no surface and no health, as a second control-plane
component, so a SIGTERM drains it with the HTTP server. The bindings are `PgRunBindings` over the
orchestrator's own pool; the credentials are the deployment's `models.endpoints.<name>.apiKey` as
`ConfiguredCredentials`, which answers `Unavailable` for a model it has no key for and for a blank
one, never an empty header. The binary's `tests/internal.rs` covers it over a real socket.

## Egress

Nothing in this crate opens a connection except `http.rs`, and it does this for every request (resource metadata,
authorization-server metadata, the token, registration and revocation endpoints):

1. `EgressPolicy::check_url` on the URL, and the request goes to the **normal form** it returns; an address written in
   the URL is also judged by `check_resolved`.
2. A name is resolved by the client's `dns_resolver` hook (`reqwest::dns::Resolve`), which resolves **once**
   (`HostLookup`), judges the answer with `EgressPolicy::check_connection` (since slice 5a the one verdict that the hook
   of `orch-tools-mcp`'s guarded client shares: it applies the lists to the host and `check_resolved` to the answer) and
   hands the client only the addresses that passed: the address that was judged is the address connected to. One refused
   address among several refuses the answer.
3. No redirect (`Policy::none()`), no proxy of the environment, a connect and a request timeout (the timeout covers the body: a
   body that drips is cut), at most 64 KiB read by default (checked against `Content-Length` and, for a body with none, as it
   arrives), `pool_max_idle_per_host(0)` (no connection outlives its request).

The policy is the deployment's: the lists change, so a stored grant's endpoints are judged again when they are used (a
refresh under a stricter list is refused with nothing sent). A refusal is `Unavailable`; the operator's log gets
`rule()` (never an address or a URL) and the API finds the refusal with `egress_refusal`.

## Dependencies

`orch-core` and `orch-ports` only among ours; `reqwest` (the workspace's, `rustls`), `url`, `serde`/`serde_json`, `sha2`,
`base64`, `getrandom` (PKCE and `state`), `jiff`, `tokio`, `tracing`, `zeroize`, `thiserror`, and `axum` (the run routes). Dev: `tower`
(`util`, to drive the router), `tracing-subscriber`, `futures`.

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- What each call does
- Leases, refresh and the URL binding
- Secrets
- Tests
