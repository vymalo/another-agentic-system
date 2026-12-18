# 7. If it stops

Part of [Back up and restore](../backup-and-restore.md).

| You see | Look at |
|---|---|
| The `ObjectStore` does not sync | the plugin is in the **operator's** namespace: `kubectl get crd objectstores.barmancloud.cnpg.io` |
| `ContinuousArchiving` False | the archiver cannot sign: the two properties, the IAM policy. WAL stays on the volume meanwhile |
| `LastBackupSucceeded` never True | `get backup`; if the first ran while the pod rolled, [take one by hand](look.md) |
| The database pod `Pending` after enabling | `sidecar.resources` is empty by default: a ResourceQuota or LimitRange asking for requests and limits on every container refuses the pod |
| A change to `s3.region`, `sidecar.env` or `sidecar.resources` has no effect | they are set at pod creation: restart the pod |
| A restore stays in `Setting up primary` with `Expected empty archive` | its server name already has files in the bucket: choose a new one |
| The orchestrator cannot reach the restored cluster | its app Secret has a new password: restart it |
| Old backups never disappear after a cutover | the sweep is per server name: delete the old folder yourself |

The restore steps are on [Restore the database](../restore-the-database.md). What the chart refuses: [its README](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#unverified). Decisions: ADR 0041, ADR 0043.
