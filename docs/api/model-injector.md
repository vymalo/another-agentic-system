---
sidebarTitle: "Model-credential injector"
---

# The model-credential injector

**Status:** built in the chart, off by default ([ADR 0101](../architecture/09-architecture-decisions.md), accepted). It is now the path for custom deployments only. A cloud run signs its model calls with its own certificate and goes to the model gateway with no bearer. This page describes a deployment that turns it on (values `injector` in `deploy/chart`; [ADR 0084](../architecture/09-architecture-decisions.md)). Values: [chart README](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-model-credential-injector-s9).

On the internal path from an agent to the model endpoint, `Authorization` and `x-account-id` are the injector's statement and nobody else's. The person's balance is **read, never assumed**. A client (the agent, a sidecar, a person with a shell in the pod) cannot choose the credential, the account charged or the balance. Its own copies of those headers are replaced, not merged.

Three cases are refused before the model endpoint sees anything. They are a caller that is not an agent pod, a run with no live lease, and a person with nothing left to spend.

More: [the objects it renders](model-injector/objects.md), [the bridge](model-injector/bridge.md), [the checks in order](model-injector/checks.md), [the balance read](model-injector/balance.md), [refusals](model-injector/refusals.md), [why the 402 is an Envoy filter](model-injector/why-the-402-is-an-envoy-filter-and-not-an.md#why-the-402-is-an-envoy-filter-and-not-an-authorino-rule).
