# What the S9 scenario does not prove

Part of the [S9 scenario](../README.md).

- The broker's caller rules are the chart's and the orchestrator's; the NetworkPolicy that keeps the route off the edge is not here.
- The ledger is a **stand-in**: it answers the wire shape of the budget read but not its secret header. The real listener wants `x-lightbridge-budget-token`, while Authorino can only present the secret as `Authorization: Bearer` ([`model-injector.md`](../../../docs/api/model-injector.md)); they need agreeing before production. It proves the injector reads, caches and refuses; not that a settlement charged the same account (no debit happens here).
- TLS on the ext-auth hop and on the agent-to-Gateway hop (Envoy Gateway v1.10's `extAuth.grpc` has no TLS field, *verified 2026-11-24*).
- The `system:auth-delegator` binding is what a deployment's operator grants, written here so the TokenReview is real. The identity check proves the caller is **an** agent pod of the accepted audience, not **the** pod the run was bound to: the run id remains a capability.
