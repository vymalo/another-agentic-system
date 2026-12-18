# 2. Turn it on

Part of [Back up and restore](../backup-and-restore.md). Add the two properties to your secret entry (the [deploy guide](../../deploy/secrets.md) calls it `my/secret/path`) **before the sync**. A failing archiver keeps WAL on the volume, so watch `ContinuousArchiving`.

Set the values, as in [`tests/backup-aws.values.yaml`](../../../../deploy/chart/tests/backup-aws.values.yaml):

```yaml [my-values.yaml]
backup:
  enabled: true
  s3:
    bucket: my-bucket
    region: my-region        # a server with none wants us-east-1
    # endpoint: https://s3.example.com   # S3-compatible; omit for AWS
    # prefix: agentic
  # retention: 28d     # default and ceiling
  # schedule: { cron: "0 17 3 * * *", immediate: true }   # six fields, seconds first
```

`bucket` and `region` are required ([all keys](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-values)). Sync, and **expect the database pod to roll once**: the Cluster gains a sidecar. With `database.instances: 1` that is a short outage (*unverified*).

Next: [look at it](look.md).
