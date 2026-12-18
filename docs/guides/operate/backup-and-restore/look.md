# Look at the backups

Part of [Back up and restore](../backup-and-restore.md), after [turning it on](turn-on.md). Unverified: no cluster.

```sh [terminal]
kubectl -n another-agentic-system get scheduledbackup,backup
kubectl -n another-agentic-system get cluster another-agentic-db \
  -o jsonpath='{range .status.conditions[*]}{.type}={.status}{"\n"}{end}'
kubectl -n another-agentic-system get objectstore another-agentic-db \
  -o jsonpath='{.status.serverRecoveryWindow}'
```

Expect `ContinuousArchiving` and `LastBackupSucceeded`. If the first backup (immediate) failed while the pod rolled, take one by hand; WAL alone restores nothing:

```sh [terminal]
kubectl cnpg backup another-agentic-db -n another-agentic-system \
  --method=plugin --plugin-name=barman-cloud.cloudnative-pg.io
```

Then [restore once](../restore-the-database.md) before you rely on it. **A backup nobody has restored is a guess.**
