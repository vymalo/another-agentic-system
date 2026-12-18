# About the restore file

Part of [Restore the database](../restore-the-database.md), after [the trial](try.md).

- It reads the `ObjectStore` `another-agentic-db` under the cluster's own name or its `backup.serverName`. **A different name finds nothing.**
- Its `storage.size`, `storage.storageClass` and image must equal `database.storage.size`, `database.storage.storageClass` and `database.imageName`: a smaller volume cannot hold the data, another PostgreSQL major cannot read it.
- It names no `secret`, so CloudNativePG makes `another-agentic-db-restore-app` with a **new random password** for `orchestrator`. The running cluster's Secret is untouched.
- A point in time is `bootstrap.recovery.recoveryTarget.targetTime`, between the oldest base backup and the last archived WAL segment.
