---
sidebarTitle: Restore the database
---

# Restore the database

This page continues [Back up and restore the database](backup-and-restore.md) at step 5. Do steps 1 to 4 there first.

## 5. Try a restore, beside the running cluster

CloudNativePG restores into a **new** cluster, never in place.
[`examples/restore-cluster.yaml`](../../../deploy/chart/examples/restore-cluster.yaml) makes `another-agentic-db-restore` from the
newest base backup and the WAL archive, and does not touch the running cluster. It deliberately has **no `plugins` entry**: a restored
cluster that archived would write into the bucket beside the source.

```sh [terminal]
kubectl -n another-agentic-system get objectstore another-agentic-db \
  -o jsonpath='{.status.serverRecoveryWindow}'                    # what can be restored
kubectl -n another-agentic-system apply -f deploy/chart/examples/restore-cluster.yaml
kubectl -n another-agentic-system get cluster another-agentic-db-restore -w   # until "Cluster in healthy state"
kubectl -n another-agentic-system exec another-agentic-db-restore-1 -c postgres -- \
  psql -d orchestrator -c 'select count(*) from threads'
kubectl -n another-agentic-system delete cluster another-agentic-db-restore   # the test is over; its volume goes with it
```

::: in-depth Three things about the restore file
Three things about that file. It reads the `ObjectStore` `another-agentic-db` under the server name `another-agentic-db` (the
cluster's own name, or its `backup.serverName`; **a different name finds nothing**). Its `storage.size`, `storage.storageClass` and
image must equal the deployment's `database.storage.size`, `database.storage.storageClass` and `database.imageName`: a smaller volume
cannot hold the data and another PostgreSQL major cannot read it. And it names no `secret`, so CloudNativePG generates
`another-agentic-db-restore-app` with a **new random password** for the owner `orchestrator`; nothing reads it, and the running
cluster's Secret is untouched. A point in time is `bootstrap.recovery.recoveryTarget.targetTime`, between the oldest base backup and
the last archived WAL segment.
:::

## 6. Replace a lost cluster

Only when `another-agentic-db` is **gone for good**: if it is merely unhealthy, repair it. A restore returns the data up to the last
archived WAL segment, so the minutes before the loss are not in it.
[`examples/restore-cutover.yaml`](../../../deploy/chart/examples/restore-cutover.yaml) keeps the name the applications use — so the
Service `another-agentic-db-rw` and the Secret `another-agentic-db-app` are the restored cluster's — and archives from then on under a
**new server name**, because CloudNativePG refuses to archive into a path that already holds another server's files
(`WAL archive check failed for server …: Expected empty archive`, and the pod stays in `Setting up primary`).

::: in-depth The cutover, as a sequence and a lifecycle
```mermaid
sequenceDiagram
  accTitle: Interaction: replacing a lost cluster
  accDescr: The operator stops the GitOps sync, deletes the lost cluster, picks a new server name, applies restore-cutover.yaml, then hands the cluster back to the chart and takes a fresh base backup.
  actor Op as Operator
  participant G as GitOps sync
  participant K as Cluster
  participant S3 as S3 bucket
  Op->>G: stop the sync: it would make an empty cluster at once
  Op->>K: delete the lost Cluster, or the empty one the sync made
  Op->>S3: choose a server name with no folder yet
  Op->>K: apply restore-cutover.yaml: recovery from the old name, archiving under the new
  Op->>K: wait for "Cluster in healthy state"
  Op->>K: remove spec.bootstrap and spec.externalClusters from the live object
  Op->>G: commit backup.serverName, and only then turn the sync back on
  Op->>K: take a base backup by hand, then read the conditions
  Op->>K: rollout restart the orchestrator: its app password is new
  Op->>S3: keep the old folder until the new cluster has run well, then delete it
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: a lost cluster replaced by a restore
  [*] --> Lost: the cluster is gone for good
  Lost --> AtRisk: a GitOps sync is on and makes an empty cluster
  Lost --> Stopped: there is no sync to stop
  AtRisk --> Stopped: the sync is stopped, the lost Cluster removed
  Stopped --> Restoring: restore-cutover.yaml applied
  Restoring --> Ready: Cluster in healthy state
  Restoring --> Blocked: Expected empty archive
  Blocked --> Restoring: a server name with no folder in the bucket
  Ready --> Managed: bootstrap removed, backup.serverName committed, sync on
  Managed --> Protected: a base backup completes
  Protected --> [*]
```
:::

The steps, in this order. **None of it has run on a cluster**: rehearse it in a scratch namespace if you can, and keep the old
server's files until it has worked.

1. **Stop the sync** of the release, if a GitOps controller syncs the chart. With it on, it creates an empty `another-agentic-db`
   (`initdb`) as soon as the lost one is gone; that cluster cannot archive into the old path, and it holds the name.
2. **Remove the lost Cluster**, or the empty one the sync made: `kubectl -n another-agentic-system delete cluster another-agentic-db`.
   Never a cluster whose volume still holds the data.
3. **Choose a new server name** that has no folder in the bucket (`aws s3 ls s3://my-bucket/<prefix>/` lists the servers), for
   example `another-agentic-db-2`, and write it in a copy of `restore-cutover.yaml` under `plugins[].parameters.serverName`. In the
   same file `externalClusters[].plugin.parameters.serverName` is the **old** name. Set `storage` and the image as in §5.
4. **Have the `ObjectStore` and the credentials in the namespace** (`get objectstore another-agentic-db`, `get secret
   another-agentic-db-backup`). If they were pruned, render the chart's file with the deployment's values and apply it by hand while
   the sync is stopped:
   ```sh [terminal]
   helm template another-agentic-system deploy/chart -n another-agentic-system -f values.yaml \
     -s templates/cnpg-backup.yaml | kubectl -n another-agentic-system apply -f -
   ```
5. **Restore**: apply your copy, then wait for `Cluster in healthy state`. If the pod's log says `Expected empty archive`, the new
   server name was not new.
6. **Take a base backup at once** (the last code block of §3), before anything else. The restored cluster archives under the new name
   from the moment it is up, but it has **no base backup** there, and WAL without one restores nothing: the schedule's next run
   may be a day away (the cron is daily), so until one completes a second loss inside that window cannot be restored.
7. **Make the live Cluster one the chart can take over.** The chart renders `bootstrap.initdb`, the restored cluster has
   `bootstrap.recovery`, and CloudNativePG refuses two bootstrap methods, which is what a sync would ask for:
   ```sh [terminal]
   kubectl -n another-agentic-system patch cluster another-agentic-db --type=json \
     -p '[{"op":"remove","path":"/spec/bootstrap"},{"op":"remove","path":"/spec/externalClusters"}]'
   ```
   A JSON patch is all or nothing: if either path is already gone (a re-run, or half of this done earlier) the whole command is
   rejected and `/spec/bootstrap` is not removed either — check with `kubectl get cluster another-agentic-db -o
   jsonpath='{.spec.bootstrap}'` first, or remove the two paths one at a time. Nothing refuses a change of the bootstrap on a
   running Cluster, and `initdb` is the method when none is given; that the operator then ignores the `initdb` a sync adds to a
   running cluster is *unverified*.
8. **Put `backup.serverName: another-agentic-db-2` in the release's values, commit it, and only then turn the sync back on.** In that
   order: a sync without the value would put the plugin entry back on the cluster's own name, which is the old path. The sync then
   adds the managed roles and the `Database` objects, which adopt the databases the restore brought back (*unverified*).
9. **Restart the orchestrator** (`rollout restart deployment/another-agentic-orchestrator`): CloudNativePG made
   `another-agentic-db-app` anew, with a new random password for `orchestrator`, and the orchestrator reads its connection string from
   that Secret at start. The chat agent and the coders keep their roles' passwords — they are in the restored data and in their own
   Secrets (*unverified*); look at their logs.
10. **Deal with the old server's folder.** It stays in the bucket and **no longer expires**, because the sweep is per server name
    (§4). Keep it until the new cluster has run well, then delete it or give its prefix a lifecycle rule: it holds people's threads.
