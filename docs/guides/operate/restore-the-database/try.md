---
sidebarTitle: "Try a restore beside the cluster"
---

# Try a restore, beside the running cluster

Part of [Restore the database](../restore-the-database.md). [`examples/restore-cluster.yaml`](../../../../deploy/chart/examples/restore-cluster.yaml) makes `another-agentic-db-restore` from the newest base backup and the WAL archive, and does not touch the running cluster. It has **no `plugins` entry**, so the restored cluster does not archive into the bucket beside the source.

```sh [terminal]
kubectl -n another-agentic-system get objectstore another-agentic-db \
  -o jsonpath='{.status.serverRecoveryWindow}'   # what can be restored
kubectl -n another-agentic-system apply -f deploy/chart/examples/restore-cluster.yaml
kubectl -n another-agentic-system get cluster another-agentic-db-restore -w   # until "Cluster in healthy state"
kubectl -n another-agentic-system exec another-agentic-db-restore-1 -c postgres -- \
  psql -d orchestrator -c 'select count(*) from threads'
kubectl -n another-agentic-system delete cluster another-agentic-db-restore   # its volume goes too
```

What the file assumes: [about the file](file-notes.md).
