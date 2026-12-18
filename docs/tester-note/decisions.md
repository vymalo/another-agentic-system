# What the owner decides or confirms

Part of the [tester note](../tester-note.md).

- **28 days or fewer, and the sentence.** At most 28 days keeps the worst case at about 30 with the daily backup; a shorter window (`21d`, `3w`) gives a margin. The invitation says "about 30 days": change both together.
- **The bucket:** its region, readers, encryption at rest and versioning rule. AWS S3 `eu-central-1` was the recommendation; the preview RustFS in the cluster is the other shape the plugin's authors test.
- **Whether to mention backups at all** before they exist: until `backup.enabled` is on, the honest sentence is that there are none.
- **The restore on netcup** proves backups can be used ([backups](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#backups)); until done, nothing here is more than the chart's design.
- **After a restore that replaces a lost cluster,** the new cluster archives under a new server name and the plugin sweeps only that one. The old server's files **no longer expire by themselves**, so "within about 30 days" holds only if someone deletes them, or the bucket's lifecycle rule does ([step 10](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#replace-a-lost-cluster)).
