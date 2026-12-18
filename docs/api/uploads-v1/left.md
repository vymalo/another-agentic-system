# Uploads: what is left

Part of [uploads (v1)](../uploads-v1.md).

In order of importance before uploads are enabled outside a development stack:

- **A bucket quota or the orphan sweep (open question 46).** Until one exists, bytes the bucket takes stay until the ingest runs, and for good if the agent never names the `uploadId`. The sweep must cover keys of deleted threads ([ADR 0043](../../architecture/09-architecture-decisions.md)). Required before uploads leave dev.
- **A bound on outstanding slots.** A job can ask for any number, each good for `artifacts.upload.ttlSecs`.
- **Not done:** the rollout (A5: AWS properties, DNS, home-os's values, the sync that runs the migration Job; the owner's), the web's upload surface (A3, stopped by the owner), adam-rs's client side.
- **Built, off by default:** the chart's files host and `NetworkPolicy` (6c), the values `orchestrator.artifacts.{s3.publicEndpoint, s3.downloads, s3.presignTtlSecs, maxPerJobBytes, upload}`, and `orchestrator artifacts migrate --from fs --to s3` with its Job (6d, [ADR 0058](../../architecture/09-architecture-decisions.md) A5.4). Do not set `artifacts.s3.downloads: redirect` for the stock web until A3 is done.
- **Owner actions in the cluster**: Traefik's access log keeps the signature in the query string unless `accesslog.fields.queryParameters.defaultMode` drops it; its `readTimeout` (60 s) cuts a slow large `PUT`; and the download signer is the read/write key, where a read-only one would do.
- No counters for downloads: redirects, failures and streams are counted nowhere.
