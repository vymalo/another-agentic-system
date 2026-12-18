# How long a backup keeps a deleted thread

Part of the [tester note](../tester-note.md).

The recovery window is **28 days**, the default and the most the chart accepts (it refuses `29d`, `30d`, `5w` and the unit `m`). The newest base backup older than the window is kept too, so with a daily backup the oldest data is about a day older than the window. A thread deleted today leaves the backups after **about 29 days**, within about 30 if the plugin deletes an obsolete backup only "after the next backup completes". That is why the ceiling is 28, not 30.

*Verified 2026-10-17* against the plugin's [retention.md](https://raw.githubusercontent.com/cloudnative-pg/plugin-barman-cloud/main/web/docs/retention.md) and [objectstore_types.go](https://raw.githubusercontent.com/cloudnative-pg/plugin-barman-cloud/main/api/v1/objectstore_types.go); the days are *unverified* in a cluster.

A versioned bucket keeps a version barman deleted until the bucket's own rule expires it, so the sentence becomes longer by that; the owner sets the rule to fit ([object_stores.md](https://raw.githubusercontent.com/cloudnative-pg/plugin-barman-cloud/main/web/docs/object_stores.md), *verified 2026-10-17*).
