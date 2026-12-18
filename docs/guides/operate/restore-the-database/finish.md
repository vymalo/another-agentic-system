# Replace a lost cluster: steps 9 and 10

Part of [Restore the database](../restore-the-database.md), after [steps 6 to 8](hand-back.md).

9. **Restart the orchestrator** (`rollout restart deployment/another-agentic-orchestrator`): `another-agentic-db-app` has a new password, read at start. The chat agent and coders keep their roles' passwords (in the restored data and their own Secrets, *unverified*); check their logs.
10. **Deal with the old folder.** It stays in the bucket and **no longer expires**, since the sweep is per server name ([retention](../backup-and-restore/retention.md)). Keep it until the new cluster has run well, then delete it or give its prefix a lifecycle rule: it holds people's threads.
