---
sidebarTitle: "The orchestrator will not start"
---

# The orchestrator will not start: migrations

Part of [Troubleshoot](../troubleshoot.md). A pod in `CrashLoopBackOff` with exit **`78`** and two PostgreSQL versions (server below the floor), or exit **`1`** and a log saying the applied migrations do not match this build (a downgrade or an edited migration).

The orchestrator migrates **at start**, under a session advisory lock. It refuses a row that did not succeed (`Dirty`), a version the history has and this build lacks (`VersionMissing`), and a differing checksum (`VersionMismatch`). **PostgreSQL 18 is the floor**, checked before any DDL ([`orch-pg-migrate`](../../../../orchestrator/crates/pg-migrate/README.md)).

| Cause | Fix |
|---|---|
| server below 18 | a `database.imageName` of 18 or later (a major move is CloudNativePG's offline in-place upgrade) |
| a downgrade (`VersionMissing`) | **no rollback**: go forward, or [restore a backup into a new cluster](../restore-the-database.md) |
| an edited migration (`VersionMismatch`) | restore the file from git: they are append-only and CI refuses an edit |
| a row that did not succeed (`Dirty`) | a run was cut short; the history names it and the migrator will not go on until it is resolved |
| the request pool goes through a pooler | set `database.directUrl` to the cluster's `-rw` Service, or the lock cannot be held |

See [One database cluster](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#one-database-cluster) and [going back](../upgrade-a-release/back.md).
