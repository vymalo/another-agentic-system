# The injector as a bridge

Part of [the model-credential injector](../model-injector.md). Since 2026-11-30 ([ADR 0101](../../architecture/09-architecture-decisions.md), amended) the injector is a short bridge until the signed path is live. Where this differs from the rest of the injector pages, the bridge rules hold.

| Rule | What it means |
|---|---|
| No budget read of its own | `injector.budget.url` is optional. Empty: no balance read, no 402 filter, no ledger secret. The `llm.` gateway's limiter (shadow mode for now) is the one check |
| Account id and key | The injector adds the deployment's gateway key and the person's account id from the run lease. No token exchange |
| The network names the caller | With `injector.agentIdentity.mode: anonymous`, adam sends `X-Run-Id` and no `Authorization` (`MODEL_AUTH=injector`). A `NetworkPolicy` on the injector's Envoy pods admits only the agents' namespace (adam-rs ADR 0067) |
| The account header is configurable | `injector.accountHeader` names it. A production gateway strips `x-account-id` from clients, so use another name such as `x-injected-account` |

The injector is its own `ClusterIP` Gateway, apart from the `llm.` gateway. The chart's `Authorino` reads only its own `AuthConfig`s, by the label `agentic.vymalo.com/authorino`.

The run id names the lease and is not a secret, so in `anonymous` mode the network policy is the whole identity. Admit the agents' namespace and nothing else.

[`cargo xtask cluster spike-bridge`](../../../dev/agent-router-spike/README.md) runs the chain in kind with an adam-shaped call.
