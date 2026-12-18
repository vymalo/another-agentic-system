# Replace a lost cluster: steps 1 to 3

Part of [Restore the database](../restore-the-database.md). Only when `another-agentic-db` is **gone for good**; if it is merely unhealthy, repair it. A restore returns data up to the last archived WAL segment.

[`restore-cutover.yaml`](../../../../deploy/chart/examples/restore-cutover.yaml) keeps the name applications use (Service `another-agentic-db-rw`, Secret `another-agentic-db-app`) and archives under a **new server name**. CloudNativePG refuses to archive into a path holding another server's files (`Expected empty archive`, pod stuck in `Setting up primary`).

**None of it has run on a cluster.** Rehearse in a scratch namespace and keep the old server's files until it works.

1. **Stop the sync** of the release, if a GitOps controller syncs the chart. It would make an empty `another-agentic-db` as soon as the lost one is gone, and that holds the name.
2. **Remove the lost Cluster**, or the empty one the sync made: `kubectl -n another-agentic-system delete cluster another-agentic-db`. Never a cluster whose volume still holds the data.
3. **Choose a new server name** with no folder in the bucket (`aws s3 ls s3://my-bucket/<prefix>/`), such as `another-agentic-db-2`. In a copy of the file set `plugins[].parameters.serverName` to it, and `externalClusters[].plugin.parameters.serverName` to the **old** name. Set `storage` and the image as in [the trial](try.md).

Next: [steps 4 and 5](replace-2.md).
