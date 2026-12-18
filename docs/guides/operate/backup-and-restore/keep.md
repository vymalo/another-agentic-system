# 5. What the backups keep

Part of [Back up and restore](../backup-and-restore.md). Two things a restore does **not** bring back. One is the **key of the stored secrets**, which lives in the secret entry, not the database. Keep that entry's history as you keep the backups, or every sealed credential is lost. The other is the **files agents hand over**, in the artifact store, which has no backup.

| Kept | Not kept |
|---|---|
| Every database of the one cluster: the orchestrator's and the agents' | The **Kubernetes Secrets**: a restored cluster gets an app Secret with a **new random password** for `orchestrator` |
| Stored credentials, as **sealed envelopes** (ADR 0046) | **The key that opens them** (in the secret entry) |
| Everything up to the **last archived WAL segment** | The minutes between it and the loss |
| A deleted thread, for the retention | Anything beyond the recovery window |
| | The **artifacts** (ADR 0032): a release's RustFS has no backup ([its section](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#artifacts-in-s3-and-rustfs)) |
