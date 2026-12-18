# The bridge at the cluster's versions (ADR 0101, amended 2026-11-30)

Part of the [S9 scenario](../README.md). `cargo xtask cluster spike-bridge` runs the chart's own injector objects in `anonymous` mode with an adam-shaped call (`X-Run-Id`, no `Authorization`). It runs on Envoy Gateway v1.8.2 and Authorino operator 0.24.0, the cluster's versions (`UPSTREAM.cluster`):

```sh
UPSTREAM_FILE=dev/agent-router-spike/UPSTREAM.cluster BRIDGE=1 cargo xtask cluster spike-up
cargo xtask cluster spike-bridge
cargo xtask cluster spike-down
```

With the mock gateway's journal as witness it asserts:

- a pod of the agents' namespace and labels reaches the gateway with no bearer. The gateway sees one `Authorization`, the lease's, and the lease's account in the configured header;
- a client's own `Authorization` and account header are replaced, never merged;
- no run id, and a lease the broker refuses, reach no gateway;
- the `NetworkPolicy` is the identity: a pod of the right labels in another namespace, and one of the right namespace with other labels, are refused;
- the broker was asked with the injector's own token.

CI runs it in `.github/workflows/injector-bridge.yml` on a change to the bridge or the chart's injector, and on demand. The NetworkPolicy checks need a CNI that enforces policy (kind's kindnet does). Agent Router stays at the spike's version in `UPSTREAM.cluster`. *Unverified* until the first run: that it runs on Envoy Gateway v1.8.2.
