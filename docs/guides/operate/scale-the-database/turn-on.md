# Cost, and turning it on

Part of [Scale the database](../scale-the-database.md).

## Cost

With `instances: 3` and a two-pod pooler you get **five pods instead of one**. They request 1.7 CPU and 3.25Gi, with a 6.5Gi memory limit and 30Gi of volumes at the default `storage.size`. The sums: 3 × 500m + 2 × 100m CPU; 3 × 1Gi + 2 × 128Mi memory; 3 × 10Gi. These are a starting point, not a measurement. The CloudNativePG operator is not the chart's.

## Order

The image must understand the key before the value appears.

1. **`orchestrator.image.tag`** at or after the commit that introduced `database.directUrl`; older images refuse the key and exit 78. `pooler-e2e` refuses to start before.
2. **The operator must know the `Pooler` kind**, older than `Database`, so any release the chart needs has it (*unverified* below 1.30.1, the e2e's version). Its default PgBouncer must be 1.21+ (1.25.2 in 1.30.1). A pinned `spec.pgbouncer.image` is not a value.
3. **`database.instances: 3` first**, and let the cluster settle (`kubectl get cluster`). Two instances and volumes are added without restarting the primary (*unverified*).
4. **Then `database.pooler.enabled: true`.** The `Pooler`, ConfigMap and Deployment arrive in one sync; the orchestrator may restart until the pooler's Service has an endpoint.

Turning it off is the same change reversed: the orchestrator reads `uri` again. A refused value names its key, and whole numbers are checked even with the pooler off.
