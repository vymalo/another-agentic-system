# Migrations at boot

Part of [Upgrade a release](../upgrade-a-release.md), after [the rollout](rollout.md).

**The orchestrator migrates when it starts**, not in a Job. `PgStore::migrate()` applies the embedded migrations on its own connection under a session advisory lock, so replicas take turns. Behind a transaction-mode pooler it migrates over `database.directUrl`, because a pooler cannot hold the lock.

1. **A migration is never edited.** They are append-only; CI checks the list against the base branch.
2. **Nothing is applied on a history that does not match.** The migrator refuses a row that did not succeed (`Dirty`). It refuses a version the history has and this build lacks (`VersionMissing`), and a differing checksum (`VersionMismatch`) ([`orch-pg-migrate`](../../../../orchestrator/crates/pg-migrate/README.md)).
3. **PostgreSQL 18 is the floor.** A server below 18 is refused before any DDL: exit `78` naming both versions.

A refused migration is not fixed by a restart. The process stays down until the cause is gone. It exits `78` for a server below the floor and `1` for a mismatched history (`VersionMissing` is `Corrupt`, not `Transient`).
