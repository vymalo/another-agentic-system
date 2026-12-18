---
sidebarTitle: Back up and restore
---

# Back up and restore the database

Turn on continuous backups of the one database cluster, read them, and restore. A restore goes into a new cluster beside the running one, or over a lost one. Every value is in the [chart's README](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#backups); these pages give the order and what each step proves.

**Proof (2026-11-28).** Mechanism, values and order come from the chart's README (backup facts *verified 2026-10-17* from the plugin's and CloudNativePG's sources) and one end-to-end run. **Nothing here ran against a real cluster, bucket or secret store.** Only the `backup-e2e` job on kind with RustFS has run ([what CI proves](backup-and-restore/ci.md)).

Names with `example.com`, `my-` or `<…>` are placeholders, except the chart's fixed `another-agentic` prefix: the cluster is `another-agentic-db`, its credentials `another-agentic-db-backup`, the orchestrator `another-agentic-orchestrator`. Examples use release `another-agentic-system`.

![Backups start Off, become Rolling when enabled, then Archiving once ContinuousArchiving is true. They are Protected after the first base backup, and Failing if archiving breaks. Turning backups off stops archiving and leaves the bucket.](backup-and-restore/lifecycle.svg)

1. [What you need](backup-and-restore/needs.md) and [the bucket](backup-and-restore/bucket.md)
2. [Turn it on](backup-and-restore/turn-on.md), then [look](backup-and-restore/look.md).
3. [How long a deleted thread stays](backup-and-restore/retention.md)
4. [Restore](restore-the-database.md)
5. [What backups keep](backup-and-restore/keep.md)
6. [What CI proves](backup-and-restore/ci.md)
7. [If it stops](backup-and-restore/if-it-stops.md)
