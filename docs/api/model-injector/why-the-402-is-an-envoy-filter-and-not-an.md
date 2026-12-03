# The model-credential injector: the headers the model endpoint may trust, and the balance a call may spend: Why the 402 is an Envoy filter and not an Authorino rule

This page is part of [The model-credential injector: the headers the model endpoint may trust, and the balance a call may spend](../model-injector.md).

## Why the 402 is an Envoy filter and not an Authorino rule

Authorino's denial status is **one code per phase**, not per rule: `response.unauthenticated.code` and
`response.unauthorized.code` (300–599) apply to every failed authorization in the `AuthConfig`. Denying a spent balance
there would answer `402` for a run with no lease, no account id or no run id as well — *verified 2026-11-25 in
`dev/agent-router-spike/`*: with `response.unauthorized.code: 402` set on the live `AuthConfig`, a request with no
`X-Run-Id` and one whose lease the broker answers `410` both returned `402`. Envoy honours the code (it is not
hard-wired to 403), so the restriction is Authorino's, not the transport's.

The chart therefore splits the judgement: **Authorino refuses what it cannot know** (a balance that could not be read,
`403`), and **the gateway refuses what it knows is spent** (`402`). The channel between them is
`x-budget-remaining`, which Authorino sets from the ledger's answer and the Lua filter reads and removes. It is stamped
the same way as `Authorization`, so a client's own copy is replaced — *verified 2026-11-25*: a zero-balance run that
sent `x-budget-remaining: 42` was still `402`, and the funded run's request reached the gateway with no
`x-budget-remaining` at all. The Lua filter refuses a missing, blank or non-numeric header with
`503 {"error":"budget_unavailable"}` too, so it fails closed even if it ever runs without the authorizer's rule
(*verified 2026-11-25*: with the `SecurityPolicy` deleted, the request was `503`, not a pass).

**The deployment's prerequisite.** Envoy Gateway v1.10 ships Lua `EnvoyExtensionPolicy` **disabled**: its
`EnvoyGateway` resource needs `extensionApis.enableLua: true` (v1.10.0, `api/v1alpha1/envoygateway_types.go`,
`ExtensionAPISettings.EnableLua`; *verified 2026-11-25* on kind, where the policy reports `Lua: Skipping Lua
EnvoyExtensionPolicy as feature is disabled in the Gateway` until the flag is on). Without it the policy is not
accepted, no request is refused with `402`, and a person at zero is refused only if some other rule catches them — so
turn the flag on with the injector.

## A client's own headers are replaced

Envoy Gateway applies the `ok_response` headers to the upstream request, and a header of the same name a client already
sent is **replaced**: exactly one of each arrives at the model endpoint. The spike's first case sends its own
`Authorization` and its own `x-account-id` and reads WireMock's request journal: it finds one `Authorization`, the leased
one, and one `x-account-id`, the lease's account — never the client's values. A fourth case sends its own
`x-budget-remaining` and is refused with `402` anyway (*verified 2026-11-24/25*, `dev/agent-router-spike/spike.sh`).

## The orchestrator's own calls: titles and descriptions

A thread's title and description are asked by the orchestrator itself, outside any run, by the
outbox worker (`crates/app/src/dispatcher/utility.rs`). Since card ANR-670 they take the same path as
an agent's call: the worker **binds a lease** and the request carries its id as `X-Run-Id`, so the
injector adds the provider key and the person's account exactly as it does for a run.

| | A run's call | The orchestrator's own call |
|---|---|---|
| Who binds | the dispatcher, at the first sight of the run's task id (ADR 0084) | the title/description worker, **before it asks the model** |
| The lease id | the root run's id (the A2A task id) | `thread:<thread id>:<title\|description>` |
| The agent | the run's agent | the thread's own agent |
| The person (the account) | the run's person | the **thread's owner** (their `sub`, an `AccountId`, ADR 0108) |
| The model | the endpoint the live card maps the pick to | the task's `endpoint` (`tasks.title` / `tasks.description`) |
| Bound again by | a retried message of the same run | an outbox retry of the same row |

**The key is `(thread, property)`, not the call.** A title is asked once per thread and the outbox
retries the row, so binding again must answer the same lease; a **different** `UserId` for the same
key is `409 run_already_bound` and the lease is never re-pointed (a thread has one owner). Note that
this one code covers **both** a run id and a utility lease id — a log reader who greps it for a run
must first ask which of the two the id is (`thread:` prefixed, or not).

**The lease is the identity, not the spend.** It names who the call is for; what it cost is the
ledger's settlement against the account the injector stamped. Settlement is idempotent by the
**lease id**, so an outbox retry that re-binds the same `(thread, property)` key cannot add a second
line: a per-call key would double-bill a retry, and a cancelled job would bill without a call.

**A bind that fails is not a title that failed.** The worker leaves the row for its retry and asks
no model: without a lease the injector refuses the call as unauthenticated, so proceeding would
turn the broker's outage into a mysterious 4xx. The thread keeps its first words and stays usable;
with no title model configured at all, nothing is written and nothing is asked.

The kind that is **not** here: `ChatModel::complete` returns the answer's text only, so this process
cannot see the call's tokens. Cost is the ledger's to settle; a usage row written here would need
the response's usage first. That is the gap this card left open.

**A selector is not proof.** `X-Run-Id` (and with it `thread:<id>:<property>`) is asserted by the
dispatcher, so a compromised dispatcher could name another person's thread — the same exposure it
already has with a run id. The boundary is **"a trusted service asserts a selection"**, not "the
selector is proof of identity". The person and the account come from the binding a trusted writer
made (`POST /internal/runs`) and the injector only reads them.

### Turning it on

The orchestrator's pod must be a caller the injector's `kubernetesTokenReview` accepts, so the chart
mounts a projected service-account token for the audience `injector.authorino.orchestratorAudience`
(empty: `<fullname>-orchestrator`) and points the model endpoint's key at it
(`apiKey: { file: /var/run/secrets/model-injector/token }`). The file is **read again at each call**,
so the kubelet's rotation is the token presented and not the startup copy. The deployment points
`model.baseUrl` at the injector's Service; the chart does not guess the route.

## What this establishes, and what it does not

**It establishes** that `Authorization` and `x-account-id` at the model endpoint are the injector's, for a request that
passed the checks above: the model credential came from the broker's lease for that run, the account id came from the
same lease, and the call was let through only after the ledger answered a positive balance for that account.

**It does not authorise a person's spend in the ledger's books.** The ledger is the source of truth and settles what
was actually spent; the injector's read is a snapshot, cached for at most `injector.budget.cacheTtlSecs`. A person can
overshoot by what they spend inside that window, and an overshoot is settled as debt, not prevented. The injector cannot
move money: it has no route that debits, and the ledger's budget read is read-only by contract.

**The account id is a person's identity-provider `sub`, not a provider account.** It is the run's person as an `AccountId`
(ADR 0108): the `sub` the deployment reads with `auth.jwt.userClaim: sub`, trimmed and lower-cased as every owner key is, an id of the closed alphabet `[A-Za-z0-9._:/-]{1,128}`
that the platform's usage contract accepts — never an e-mail address, a provider account, a ledger-service account number or an
API key id (ADR 0084). A deployment keyed by e-mail is refused: the broker answers `422 account_not_opaque`, the lease is not
lent, and the injector's call fails closed (`403`).

**The run id is a capability, not a proof of ownership.** The injector checks that the caller is *an* agent pod it
accepts; it does not check that the caller is *the* pod the run was bound to. Any pod holding a service-account token of
the accepted audience and a live run id gets that run's lease. The NetworkPolicy that keeps other pods from reaching
the Gateway, and the broker's binding rules, are the walls around that — not this contract.

**Not covered yet.** TLS on the ext-auth hop and on the agent-to-Gateway hop is not rendered (Envoy Gateway v1.10's
`extAuth.grpc` has no TLS field, *verified 2026-11-24*); the broker's injector token is the seam
`SharedTokens::with_injector`, which the orchestrator binary does not yet pass, so until that wiring lands every lookup
answers `401` and every model call through the injector fails closed (see the chart README). And the ledger side does not
match yet, stated plainly: the deployment's budget listener reads its secret from `x-lightbridge-budget-token`
(in the source of its budget read, *verified 2026-11-25*), while Authorino v0.26.4's `sharedSecretRef`
can only present it as `Authorization: Bearer`. The chart sends the bearer; the real listener needs to accept it, or a
rewriter has to stand between them, before this is wired in production.
