# CRD schemas for kubeconform

The chart renders custom resources: a CloudNativePG `Cluster` and `Database`s, an `ExternalSecret` and, when enabled, a `ScheduledBackup`, the barman-cloud `ObjectStore`, a `Pooler`, a Traefik `Middleware` and a `PrometheusRule`. The `Deploy` workflow validates them (and `examples/restore-cluster.yaml` and `restore-cutover.yaml`) with kubeconform against the schemas here. They are vendored because a live catalog that answered HTTP 500 once skipped a whole image job in adam-rs's CI. The core Kubernetes schemas are still downloaded, and the workflow retries.

| File | Resource | Enabled by |
|---|---|---|
| `postgresql.cnpg.io/cluster_v1.json` | `Cluster` | always |
| `postgresql.cnpg.io/database_v1.json` | `Database` (CNPG 1.25+) | always |
| `postgresql.cnpg.io/pooler_v1.json` | `Pooler` | `database.pooler.enabled` |
| `postgresql.cnpg.io/scheduledbackup_v1.json` | `ScheduledBackup` | `backup.enabled` |
| `barmancloud.cnpg.io/objectstore_v1.json` | `ObjectStore` | `backup.enabled` |
| `external-secrets.io/externalsecret_v1.json` | `ExternalSecret` | always |
| `traefik.io/middleware_v1alpha1.json` | `Middleware` (`rateLimit`) | `ingress.rateLimit.enabled` |
| `monitoring.coreos.com/prometheusrule_v1.json` | `PrometheusRule` | `alerts.enabled` |

More: [where they come from](provenance.md).

[Updating them](update.md).
