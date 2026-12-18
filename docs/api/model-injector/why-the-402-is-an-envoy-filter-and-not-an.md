# Why the 402 is an Envoy filter and not an Authorino rule

Part of [the model-credential injector](../model-injector.md).

Authorino sets one denial code per phase (`response.unauthenticated.code`, `response.unauthorized.code`, 300–599), not one per rule. A `402` there would also answer a run with no lease, account id or run id. On the live `AuthConfig`, a request with no `X-Run-Id` and one whose lease the broker answered `410` both returned `402`.

So the judgement is split:

- **Authorino refuses what it cannot know**: a balance it could not read gets `403`.
- **The gateway refuses what it knows is spent**: `402`.

They talk through `x-budget-remaining`. Authorino sets it from the ledger's answer, and the Lua filter reads and removes it. It is stamped like `Authorization`, so a client's own copy is replaced: a zero-balance run that sent `x-budget-remaining: 42` still got `402`.

The Lua filter answers `503 {"error":"budget_unavailable"}` for a missing, blank or non-numeric header. It fails closed even without the authorizer's rule: with the `SecurityPolicy` deleted, the request was `503`.

**Prerequisite.** Envoy Gateway v1.10 ships Lua `EnvoyExtensionPolicy` disabled. Set `extensionApis.enableLua: true` on its `EnvoyGateway` resource, or the policy is not accepted and nothing is refused with `402`.

More on the injector:

- [Client headers are replaced](client-headers-are-replaced.md)
- [The orchestrator's own calls](the-orchestrator-s-own-calls.md)
- [What this establishes](what-this-establishes.md), [and what it does not](what-it-does-not-establish.md)
