# 1. What you need

Part of [Back up and restore](../backup-and-restore.md). Backups are **off by default** (`backup.enabled: false`); off, the render is unchanged.

On, the chart renders an `ObjectStore`, a `ScheduledBackup`, an `ExternalSecret` and a `spec.plugins` entry on the Cluster. The mechanism is CloudNativePG's **barman-cloud plugin** (the in-tree `barmanObjectStore` is deprecated from 1.26): WAL is archived as written, a base backup daily (ADR 0041).

| Need | Why | Your value |
|---|---|---|
| CloudNativePG 1.26+ (1.27+ recommended) | the plugin's floor | |
| Helm chart `plugin-barman-cloud`, in the **operator's namespace** | serves the `ObjectStore` (0.8.1, plugin v0.15.1, 2026-10-17) | |
| cert-manager | the plugin needs it | |
| A bucket of its own, and an IAM user | WAL and base backups | `backup.s3.bucket`, `.region`, `.endpoint` |
| Two properties in your `externalSecrets.key` entry | the archiver signs with them | `backup_s3_access_key_id`, `backup_s3_secret_access_key` |

Check the plugin's CRD first (*unverified*). Without it the sync fails on the `ObjectStore` only.

```sh [terminal]
kubectl get crd objectstores.barmancloud.cnpg.io
```

Next: [the bucket](bucket.md).
