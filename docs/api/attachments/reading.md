# Attachments: who can read it

Part of [Attachments (v1)](../attachments.md).

## Who can read it

```
POST /rpc/procedure.readArtifact     { threadId, sha256, download? }     a stream of FileFrame
```

It checks `artifact.read` over the thread ([ADR 0032](../../architecture/09-architecture-decisions.md), decision 8), which only the owner holds. Another person gets the `404` of a missing file: **uploading does not widen who can read it**. The key is per thread and content, so one thread never reads another's file by hash. `download`, the inline types and the safe type are in [`uploads-v1.md`](../uploads-v1/downloads-a1.md#downloads-a1). Deleting the thread erases its files; a thread idle past `retention.filesDays` loses them and `readArtifact` answers `file_erased` ([ADR 0094](../../architecture/09-architecture-decisions.md)).
