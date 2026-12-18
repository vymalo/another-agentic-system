# Going back: there is no downgrade

Part of [Upgrade a release](../upgrade-a-release.md). Once a release's migrations have run, the previous build cannot start: its migrator returns `VersionMissing` for a migration it does not know. A replica of the older build that is already running keeps running. But a `helm rollback` or a reverted tag becomes a CrashLoopBackOff on the first new pod.

The way back is one of two, and neither is a rollback:

- **Forward.** Fix the value, configuration or image and upgrade again. A release is signed and immutable; a fix is a new version.
- **Restore.** Put the database back from a backup into a **new** cluster and cut over, with the older image: [Restore the database](../restore-the-database.md). **Backups are off by default**: with `backup.enabled` false there is nothing to restore, and this is when you find out ([backups](../backup-and-restore.md)).

Before you upgrade, ask: do I have a backup, and can I go forward from here? A release that changes the schema is a one-way door.
