# The pooler end-to-end's files

Part of the [pooler end-to-end](README.md).

- `pooler-e2e.sh`: the scenario.
- `values.yaml`: layered over the chart's, with three instances, a two-pod pooler, one mock agent, no chat, no model.
- `UPSTREAM`: the facts and where each was verified. Shared pins are in [`backup-e2e/UPSTREAM`](../backup-e2e/UPSTREAM) and [`ratelimit-e2e/UPSTREAM`](../ratelimit-e2e/UPSTREAM).
- The client crate `orchestrator/crates/pooler-e2e`: the generated SDK in CBOR, one command per call.
