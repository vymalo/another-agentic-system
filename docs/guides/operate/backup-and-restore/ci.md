# 6. What CI proves

Part of [Back up and restore](../backup-and-restore.md). [`backup-e2e.yml`](../../../../.github/workflows/backup-e2e.yml) runs [`cargo xtask cluster backup-e2e`](../../../../tools/xtask/src/cluster/backup.rs) on a fresh kind cluster. It installs cert-manager, CloudNativePG and the barman-cloud plugin (pinned in `UPSTREAM`), with RustFS as the S3 server. It applies the chart's rendered objects (cron every minute, ExternalSecrets off), then [`restore-cluster.yaml`](../../../../deploy/chart/examples/restore-cluster.yaml) as written.

## It asserts, in order

- The Cluster has the sidecar and `ContinuousArchiving` becomes True.
- A base backup made after a first thread is `completed`, `method: plugin`, and `LastBackupSucceeded` is True.
- With the schedule suspended, a second thread's WAL segment is archived: **only the WAL has it**.
- The restored cluster is Ready, and `SELECT title FROM threads` returns **both** titles.
- The bucket still has **one** server folder, as the restored cluster archives nothing.

## Scope

**Required by nothing.** It runs on pull requests touching the database templates, helpers, `values.yaml`, restore examples or `tests/backup-e2e/`; weekly; on demand. The README quotes run 39008626108 at `0e017d3` (*verified 2026-10-17*),.

**Not proven:** a managed cluster (its version, GitOps controller, storage class and the pod roll), an AWS bucket and IAM user, and the credentials' ExternalSecret. Also: **the retention**, the [cutover](../restore-the-database.md), a point in time, and a database with the chat agent's and coders' roles.
