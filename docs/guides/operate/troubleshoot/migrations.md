---
sidebarTitle: "The orchestrator will not start"
---

# The orchestrator will not start: migrations

Part of [Troubleshoot](../troubleshoot.md). A pod in `CrashLoopBackOff` shows one of two things. Exit **`78`** with two PostgreSQL versions means the server is below the floor. Exit **`1`** with a log saying the applied migrations do not match this build means a downgrade or an edited migration.

It migrates **at start**, under a session advisory lock, and refuses a row that did not succeed (`Dirty`), a version the history has and this build lacks (`VersionMissing`), and a differing checksum (`VersionMismatch`). **PostgreSQL 18 is the floor**, checked before any DDL ([`orch-pg-migrate`](../../../../orchestrator/crates/pg-migrate/README.md)).

| Cause | Fix |
|---|---|
| server below 18 | a `database.imageName` of 18 or later (a major move is CloudNativePG's offline in-place upgrade) |
| a downgrade (`VersionMissing`) | **no rollback**: go forward, or [restore a backup into a new cluster](../restore-the-database.md) |
| an edited migration (`VersionMismatch`) | restore the file from git: they are append-only and CI refuses an edit |
| a row that did not succeed (`Dirty`) | a run was cut short; resolve the migration the history names |
| the request pool goes through a pooler | set `database.directUrl` to the cluster's `-rw` Service, or the lock cannot be held |

See [One database cluster](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#one-database-cluster) and [going back](../upgrade-a-release/back.md).
