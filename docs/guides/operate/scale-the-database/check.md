# Check it, and what CI proves

Part of [Scale the database](../scale-the-database.md).

## Check (unverified: no cluster)

```sh [terminal]
kubectl -n my-namespace get cluster,pods
kubectl -n my-namespace get pooler
kubectl -n my-namespace logs deployment/another-agentic-orchestrator | grep -i 'directUrl'
```

Expect the cluster `Ready` with three instances, a `Pooler` with two pods, and the log line `database.directUrl is set`. The ConfigMap's `url` and `directUrl` are `{ env: … }` references, and no rendered object carries a password.

Next: [what CI proves](ci.md). Related: [Rate limit](../rate-limit.md), [One database cluster](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#one-database-cluster).
