# 6. What CI proves

Part of [Back up and restore](../backup-and-restore.md). [`backup-e2e.yml`](../../../../.github/workflows/backup-e2e.yml) runs [`backup-e2e.sh`](../../../../deploy/chart/tests/backup-e2e/backup-e2e.sh) on a fresh kind cluster: cert-manager, CloudNativePG and the barman-cloud plugin (pinned by version and SHA-256 in `UPSTREAM`), and RustFS as the S3 server. It applies the chart's rendered objects (cron every minute, ExternalSecrets off), then [`restore-cluster.yaml`](../../../../deploy/chart/examples/restore-cluster.yaml) as written.

## It asserts, in order

- The Cluster has the sidecar and `ContinuousArchiving` becomes True.
- A base backup made after a first thread is `completed`, `method: plugin`, and `LastBackupSucceeded` is True.
- With the schedule suspended, a second thread's WAL segment is archived: **only the WAL has it**.
- The restored cluster is Ready and `SELECT title FROM threads` returns **both** titles.
- The bucket still has **one** server folder, as the restored cluster archives nothing.

## Scope

**Required by nothing.** It runs on pull requests touching the database templates, helpers, `values.yaml`, the restore examples or `tests/backup-e2e/`; weekly; on demand. The README quotes run 39008626108 at `0e017d3` (*verified 2026-10-17*),.

**Not proven:** a managed cluster (version, GitOps controller, storage class, the pod roll), an AWS bucket and IAM user, the credentials' ExternalSecret, **the retention**, the [cutover](../restore-the-database.md), a point in time, or a database with the chat agent's and coders' roles.
