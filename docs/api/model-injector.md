---
sidebarTitle: "Model-credential injector"
---

# The model-credential injector: the headers the model endpoint may trust, and the balance a call may spend

> **Status: built in the chart, off by default, and from 2026-11-26 the path for completely custom deployments only**
> ([ADR 0101](../architecture/09-architecture-decisions.md),
> accepted 2026-11-26): a cloud run of ours signs its model calls with a certificate of the run's own and goes to the model gateway
> with no bearer, so it never reaches the injector, and its binding has no lease. What follows describes the injector
> for a deployment that turns it on (`deploy/chart`, values `injector`; [ADR 0084](../architecture/09-architecture-decisions.md)).
> The transport and the refusals are proven in kind by [`dev/agent-router-spike/`](../../dev/agent-router-spike/README.md)
> (*verified 2026-11-24/25*). The deployment's turn-on values and the object list are in
> [`deploy/chart/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-model-credential-injector-s9).

This page settles two things: on the **internal** path from an agent to the model endpoint, `Authorization` and
`x-account-id` are the injector's statement and nobody else's, and the **person's balance is read, never assumed**. A
client — the agent, a sidecar, a person with a shell in the pod — cannot choose the model credential, the account the
call is charged to, or the balance it is judged by; its own copies of those headers are replaced, not merged. A caller
the injector does not accept as an agent pod, a run with no live lease, and a person with nothing left to spend are
refused before the model endpoint sees any request.

## The bridge (2026-11-30): the injector until the signed path is live

The owner chose to run the injector as a short bridge to the signed path of ADR 0101.
[ADR 0101](../architecture/09-architecture-decisions.md), amended 2026-11-30, records the decision.
The bridge changes four things from the rest of this page. Where this page says otherwise, the bridge rules hold.

| Rule | What it means |
|---|---|
| No budget read of its own | `injector.budget.url` is optional. Empty, and the injector reads no balance and renders no 402 filter and no ledger secret. The `llm.` gateway's limiter, in shadow mode for now, is the one check. |
| The account id and the key | The injector adds the deployment's gateway key and the person's account id from the run lease. There is no token exchange. |
| The caller is known by the network | With `injector.agentIdentity.mode: anonymous`, adam sends `X-Run-Id` and no `Authorization` (`MODEL_AUTH=injector`, adam-rs `crates/adam-model/src/credentials.rs`, tags v0.7.0 and v0.9.0). A `NetworkPolicy` on the injector's Envoy pods admits only the agents' namespace. This is how adam-rs ADR 0067 identifies an agent. |
| The account header is a value | `injector.accountHeader` names the header that carries the account id. A production gateway strips `x-account-id` from clients, so it uses another name, such as `x-injected-account`. |

The injector is a separate `ClusterIP` Gateway, apart from the `llm.` gateway.
The chart's `Authorino` instance reads only its own `AuthConfig`s, by the label `agentic.vymalo.com/authorino`.
The run id names the lease and is not a secret, so the network policy is the whole identity in `anonymous` mode.
Admit the agents' namespace and nothing else.

[`dev/agent-router-spike/bridge.sh`](../../dev/agent-router-spike/README.md) runs this chain in kind with an adam-shaped call: `X-Run-Id` and no bearer.
The chart README has the values: [`deploy/chart/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-model-credential-injector-s9).

## The thread token (2026-12-03): the run id alone opens nothing

[ADR 0084](../architecture/09-architecture-decisions.md), amended 2026-12-03, ends the run id as a bare selector.
Before it, any agent pod that reached the injector could name another thread's run and spend for that thread's person.

- **The agent sends its thread token.** Beside `X-Run-Id`, every call carries `X-Thread-Token`: the `thread-tools/v1`
  token the orchestrator gave the agent for the thread (`docs/api/thread-tools-v1.md`). The orchestrator's own title and
  description calls mint one for their thread.
- **The broker checks it.** The AuthConfig forwards the header with the lease lookup. The broker verifies it with the
  thread-tools keys and lends the lease only when the token's thread and agent are the binding's. Each binding names its
  thread (`POST /internal/runs` takes `thread`).
- **Nothing is cached by run id.** `injector.broker.cacheTtlSecs` is gone, and the chart refuses it: a lease cached for a
  run would be lent to the next caller naming that run.
- **The token stops at the injector.** The Lua filter removes `X-Thread-Token` before the model endpoint.

A call with no thread token is refused at the authorizer (`403`). The broker answers `401 thread_token_required`,
`401 thread_token_invalid` (signature, key, issuer, audience or lifetime) or `403 thread_mismatch`, and the injector
turns each into its `403`.

## Who the injector is

The injector is the objects [`deploy/chart/templates/injector.yaml`](../../deploy/chart/templates/injector.yaml)
renders, all of them optional:

| Object | Its part |
|---|---|
| `Gateway` + `EnvoyProxy`, `ClientTrafficPolicy` | Agent Router's Gateway on Envoy Gateway, `ClusterIP`, no Ingress and no edge route; the agents reach the Service it pins. |
| `Backend` (+ `BackendTLSPolicy` for `https`), `AIServiceBackend`, `AIGatewayRoute` | the deployment's model endpoint, selected by `injector.modelHeader: injector.model`; Agent Router generates the `HTTPRoute`. |
| `Authorino`, `AuthConfig` | the external authorizer: authenticate the calling pod, look up the run's lease, read the person's balance, stamp the headers. |
| `SecurityPolicy` (`extAuth.grpc`) | applies Authorino to the generated `HTTPRoute`, not to the whole Gateway. |
| `EnvoyExtensionPolicy` (Lua) | refuses a **spent** balance with `402` — the one refusal Authorino cannot produce per rule — and removes the balance header before the model. |
| `ExternalSecret` ×2 | the injector's broker token and the ledger's shared secret, by AWS property name, never a value. |

**The caller is a pod, identified by its service-account token.** `authentication.agent` is a
`kubernetesTokenReview` of the bearer the caller presents, against the audiences in
`injector.authorino.audiences` (empty: Authorino's own default, the protected service's host name). A token from
another audience, an expired one, or no token at all is not an agent pod as far as the injector is concerned. No other
input is used for identity: not a source address, not a pod name, not a header.

**The balance is a read, never a debit.** At every model call the injector calls the usage ledger's budget read for the
lease's account id — `GET <injector.budget.url>/budget/v1/remaining?account_id=<accountId>`, in the ledger's own micro-USD,
behind the shared secret in `injector.budget.tokenProperty`. It never books an entry, never reserves credit and never
moves money: **the ledger is the source of truth and the injector can only refuse**. A call the injector refuses costs
nothing; a call it lets through is settled later by the ledger's own settlement, against the same account. The two
consequences worth saying: the balance a person sees is the ledger's, not the injector's, and an overshoot is possible
by what they spend inside the balance's cache TTL (below) until settlement books it.

## What is checked, in order

```mermaid
sequenceDiagram
  accTitle: Interaction: what is checked, in order
  accDescr: A sequence diagram, between agent pod, injector Gateway (Agent Router), Authorino (ext-auth), broker, internal listener, ledger, budget read, Envoy Lua filter (balance), model endpoint.
  participant A as agent pod
  participant G as injector Gateway (Agent Router)
  participant Z as Authorino (ext-auth)
  participant B as broker, internal listener
  participant L as ledger, budget read
  participant X as Envoy Lua filter (balance)
  participant M as model endpoint
  A->>G: POST /v1/chat/completions, Authorization: its SA token, X-Run-Id: r, X-Thread-Token: t
  G->>Z: ext_authz gRPC, every request header
  Z->>Z: TokenReview(bearer) against injector.authorino.audiences
  alt token not accepted
    Z-->>G: 401, no response headers
  else accepted
    Z->>B: GET /internal/runs/r/lease, the injector's own token, X-Thread-Token: t
    B-->>Z: 200 {token, accountId, expiresAt} or 401/403/404/410
    Z->>L: GET /budget/v1/remaining?account_id=<accountId>, the injector's own secret
    L-->>Z: 200 {remaining_micros, period, next_reset_at} or 401/400/503
    Z->>Z: run id, lease.token, lease.accountId non-empty, remaining_micros readable
    alt any check fails
      Z-->>G: 403, no response headers
    else all pass
      Z-->>G: ok_response Authorization: Bearer token, x-account-id, x-budget-remaining
      G->>X: the request, one of each header
      alt remaining_micros <= 0
        X-->>G: 402 {"error":"model_locked"}
      else credit left
        X->>M: the request without x-budget-remaining and x-thread-token
      end
    end
  end
```

1. **Authentication.** The presented bearer is the calling pod's projected service-account token; a `TokenReview` must
   accept it for one of the configured audiences. Failure is `401` at the authorizer. The broker is not asked and the
   model endpoint receives nothing.
2. **A run id and a thread token are present.** `X-Run-Id` (the root run's id, ADR 0067 decision 1) and
   `X-Thread-Token` must be non-empty. Absent or empty, the authorizer answers `403`; it does not call the broker.
3. **The broker returns that run's live lease, for the injector's own identity and the agent's thread.** Authorino calls
   `GET {broker}/internal/runs/{X-Run-Id}/lease` with `X-Thread-Token`. It sends the token in the injector's Secret as
   `Authorization: Bearer <token>`. The orchestrator knows that token as `server.internal.injector`, from the same AWS property.
   Without that key every lookup is a `401`. Nothing is cached (see the thread token, above). A refusal leaves the lease
   metadata unset. A refusal is a `401 unauthenticated`, `401 thread_token_required`, `401 thread_token_invalid`,
   `403 thread_mismatch`, a `404 run_not_bound`, a `410 lease_expired` or an unreachable broker.
4. **The lease carries a token and an account id.** Both must be non-empty: `authorization.lease` denies a lease with
   no token, and `authorization.account-id` denies one that names no account.
5. **The ledger's budget read answers for that account.** Authorino asks the ledger with the lease's `accountId` — a
   second metadata call, in a priority group **after** the lease, since it needs the account the lease named — and
   caches it per account for `injector.budget.cacheTtlSecs` (`10` s by default, 1 to 30).
   - **Why 10 s.** A balance moves slower than a lease, so caching it is worth something; but a stale balance lets a
     person overspend by whatever they spend inside the TTL. Ten seconds bounds that to a handful of model calls and
     still cuts the ledger's reads by an order of magnitude. A TTL above 30 s is refused: past that it is no longer a
     balance, it is a memory.
   - **An account the ledger has never seen is a zero balance** (`200`, `0`), not a 404 — the ledger's own rule
     (a decision of the ledger's own). Zero credit is the fail-closed answer: the unknown person spends nothing, and the
     refusal is the same shape as a person who has spent everything, so there is one "you cannot spend" to document
     and one for a client to handle.
   - **A ledger that cannot answer** (`503 budget_unavailable`, a timeout, a wrong secret) leaves the metadata unset
     and `authorization.budget-readable` refuses with `403`. An outage is not a person's spending, so it is not
     reported as one; it is still a refusal, never a zero and never a pass.
6. **The headers are stamped from the lease and the ledger only.** `response.success.headers` sets `Authorization` to
   `Bearer {auth.metadata.lease.token}`, `x-account-id` to `{auth.metadata.lease.accountId}` and
   `x-budget-remaining` to `{auth.metadata.budget.remaining_micros}` — all `plain.selector`s, never `plain.value` and
   never a literal (Authorino v0.26.4 emits a static `plain.value` as a Go struct dump, *verified 2026-11-24*).
7. **A spent balance is refused with `402`.** `remaining_micros` is signed and unclamped: `0` or negative (an
   overshoot) means nothing left. The `EnvoyExtensionPolicy`'s Lua filter reads `x-budget-remaining` after ext-auth,
   answers `402` with `{"error":"model_locked"}` — the slug ADR 0084 gives a run parked for its person's balance — and
   removes the header so the person's balance never reaches the model endpoint.

| What went wrong | Answer at the injector | What the model endpoint sees |
|---|---|---|
| no bearer, or a token for another audience | `401` | nothing; the broker is not asked |
| no `X-Run-Id`, or no `X-Thread-Token` | `403` | nothing |
| the broker refuses (401, 403 `thread_mismatch`, 404 `run_not_bound`, 410 `lease_expired`, 422 `account_not_opaque`) | `403` | nothing |
| a lease with no token | `403` | nothing |
| a lease with no account id | `403` | nothing |
| the ledger refuses or cannot answer (401, 503, timeout) | `403` | nothing |
| the person's balance is zero, negative, or the account is unknown | `402 {"error":"model_locked"}` | nothing |
| every check passes | the request goes on | one `Authorization`, one `x-account-id`, the lease's values; no balance header and no thread token |

## More of this page

These sections are on pages of their own:

- [Why the 402 is an Envoy filter and not an Authorino rule](model-injector/why-the-402-is-an-envoy-filter-and-not-an.md#why-the-402-is-an-envoy-filter-and-not-an-authorino-rule)
- [A client's own headers are replaced](model-injector/why-the-402-is-an-envoy-filter-and-not-an.md#a-clients-own-headers-are-replaced)
- [The orchestrator's own calls: titles and descriptions](model-injector/why-the-402-is-an-envoy-filter-and-not-an.md#the-orchestrators-own-calls-titles-and-descriptions)
- [What this establishes, and what it does not](model-injector/why-the-402-is-an-envoy-filter-and-not-an.md#what-this-establishes-and-what-it-does-not)
