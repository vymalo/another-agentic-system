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

Envoy Gateway applies the `ok_response` headers to the upstream request. Each one **replaces** a header of the same name
that a client already sent, so exactly one of each arrives at the model endpoint. The spike's first case sends its own
`Authorization` and its own `x-account-id`, then reads WireMock's request journal. The journal holds one `Authorization`,
the leased one, and one `x-account-id`, the lease's account: never the client's values. A fourth case sends its own
`x-budget-remaining`, and the gateway still answers `402` (*verified 2026-11-24/25*, `cargo xtask cluster spike`).

## The orchestrator's own calls: titles and descriptions

A thread's title, description and suggestions are asked by the orchestrator itself, outside any run, by the
outbox worker (`crates/app/src/dispatcher/utility.rs`). **They no longer go through the injector or the broker's
lease** (ADR 0123). The worker sends the call to `orchestrator.tasks.baseUrl`, the model gateway, and signs it in process
with the orchestrator's own leaf (ADR 0126). The orchestrator holds no model key and sends no bearer.

What the call carries instead is the person's signed prompt: the envelope and binding stored with the latest
message of the thread, sent byte for byte (base64url) in the headers `Prompt-User-Signature` and `Prompt-Binding`.
The call goes to `POST {baseUrl}/responses` (OpenAI Responses wire).

| The gateway answers | The orchestrator |
|---|---|
| `200` | uses the text |
| `403`, `error.code` `prompt_expired` | skips, silently: the thread keeps its first words |
| `403`, `error.code` `prompt_signature_invalid` | skips, and logs one warning without the value |
| any other refusal | the existing "could not be had now" path |

**No stored envelope, no call.** A thread whose latest message was posted without a signed prompt (an API
client that sent none, a message from a surface that cannot sign) is not asked: the worker logs one debug line,
never the envelope, and the thread keeps its first words. A signed fork needs a `messageId` for the same
reason: the fork copies the signed message it names, and without one there is nothing to carry.

### Turning it on

The deployment points `model.baseUrl` at the injector's Service for the agents; the chart does not guess the
route. The orchestrator's own model calls do not use it (above): the chart mounts no token for them.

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
