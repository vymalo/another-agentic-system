# What the injector does not establish

Part of [the model-credential injector](../model-injector.md).

**It does not authorise spend in the ledger's books.** The ledger settles what was spent. The injector reads a snapshot cached for at most `injector.budget.cacheTtlSecs`, so a person can overshoot by what they spend in that window. An overshoot is settled as debt, not prevented. The injector has no route that debits, and the ledger's budget read is read-only.

**The run id is a capability, not proof of ownership.** The injector checks that the caller is an agent pod it accepts, not that it is the pod the run was bound to. Any pod with a service-account token of the accepted audience and a live run id gets that run's lease. The NetworkPolicy and the broker's binding rules are the walls here.

**Not covered yet**

- TLS on the ext-auth hop and the agent-to-Gateway hop: Envoy Gateway v1.10's `extAuth.grpc` has no TLS field.
- The broker's injector token (`SharedTokens::with_injector`) is not passed by the orchestrator binary. Until it is, every lookup answers `401` and every model call through the injector fails closed (see the chart README).
- The ledger's budget listener reads its secret from `x-lightbridge-budget-token`, but Authorino v0.26.4's `sharedSecretRef` can only send `Authorization: Bearer`. The chart sends the bearer. The listener must accept it, or a rewriter must sit between them, before production.
