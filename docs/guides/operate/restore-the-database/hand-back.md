# Replace a lost cluster: steps 6 to 8

Part of [Restore the database](../restore-the-database.md), after [steps 1 to 5](replace.md).

6. **Take a base backup at once** ([how](../backup-and-restore/look.md)). The restored cluster archives under the new name but has **no base backup** there, and WAL alone restores nothing. The cron is daily, so until one completes, a second loss cannot be restored.
7. **Make the live Cluster one the chart can take over.** The chart renders `bootstrap.initdb`; the restored one has `bootstrap.recovery`; CloudNativePG refuses two:
   ```sh [terminal]
   kubectl -n another-agentic-system patch cluster another-agentic-db --type=json \
     -p '[{"op":"remove","path":"/spec/bootstrap"},{"op":"remove","path":"/spec/externalClusters"}]'
   ```
   A JSON patch is all or nothing: if either path is already gone, nothing is removed. Check `kubectl get cluster another-agentic-db -o jsonpath='{.spec.bootstrap}'` first, or remove them one at a time. That the operator ignores the `initdb` a sync adds to a running cluster is *unverified*.
8. **Put `backup.serverName: another-agentic-db-2` in the release's values, commit it, and only then turn the sync on.** Without it a sync puts the plugin back on the old path. The sync adds the managed roles and `Database` objects, which adopt the restored databases (*unverified*).

Next: [steps 9 and 10](finish.md).
