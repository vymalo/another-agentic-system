# The bucket and its user

Part of [Back up and restore](../backup-and-restore.md), after [what you need](needs.md).

The IAM user may list, read, write and delete **under the prefix** only. It **must not be the artifacts' user**. The orchestrator's pod reads those keys, these keys can delete the backups, and the chart refuses the same property names for both. The action list is in barman-cloud's documentation (*unverified* here).

If the bucket is versioned, a deleted version survives as non-current until a rule expires it. Set a lifecycle rule so no version outlives [the retention you tell people](retention.md). Expire current versions a few days after the recovery window, non-current ones later (*unverified*).
