# Where the CRD schemas come from

Part of the [schemas](README.md). All come from [datreeio/CRDs-catalog](https://github.com/datreeio/CRDs-catalog) at commit `ad3b08c5045129d7bb1eeffd8e61719b2c8dd1e2`, fetched with `curl` from `raw.githubusercontent.com/datreeio/CRDs-catalog/<commit>/<path>` (HTTP 200).

- `Cluster` and `ExternalSecret` are byte-for-byte copies of vymalo/another-adam-rs `deploy/coder/tests/schemas` (fetched 2026-09-29, copied 2026-10-03). `Database` came from the same commit (2026-10-04), so the two CNPG schemas share a release; adam-rs has none.
- `ScheduledBackup` and `ObjectStore`: 2026-10-17. That `ObjectStore` is an older plugin release than the current one (its `instanceSidecarConfiguration` has `env`, `resources`, `retentionPolicyIntervalSeconds`, not the later `logLevel` and `additionalContainerArgs`). So the chart uses only fields it knows: `-strict` would reject a newer one.
- `Middleware`: 2026-10-28; it describes Traefik v3.6 (`rateLimit` has `average`, `burst`, `period`, `sourceCriterion`, `redis`). The Traefik that `tests/ratelimit-e2e` runs (v3.7.16) accepts the same fields.
- `Pooler`: 2026-10-28; it has `spec.cluster`, `type`, `instances`, `template`, `pgbouncer.poolMode` and `pgbouncer.parameters`, all the chart writes. `-strict` rejects a field the copy lacks, such as a later `imageCatalogRef` (not set).
- `PrometheusRule`: 2026-11-28. It validates the shape (`expr`, `for`, labels), not PromQL.
