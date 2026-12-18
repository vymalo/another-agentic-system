# A2A extension: uploads (v1): Downloads (A1), part 12

Part 12 of [A2A extension: uploads (v1): Downloads (A1)](downloads-a1.md).

- **Built in 6c (2026-10-14), off by default:** the chart's public files host and its `NetworkPolicy` (`rustfs.ingress`), and the values `orchestrator.artifacts.{s3.publicEndpoint, s3.downloads, s3.presignTtlSecs, maxPerJobBytes, upload}`. The proxy's access log has no query string. **Built in 6d (2026-10-14):** `orchestrator artifacts migrate --from fs --to s3` and the chart's Job for it (`orchestrator.artifacts.migrate`, off by default). Which copy the files of the directory store into the bucket under the same keys ([ADR 0058](../../architecture/09-architecture-decisions.md) A5.4); nothing of it touches this contract. **Not done:** the rollout itself (A5). It covers the AWS properties, DNS, home-os's values, the sync that runs the Job, and the deletion of the claim, which is the owner's. The web's upload surface and its policy for the files host (A3, stopped by the owner), and adam-rs's client side. Downloads by redirect (A1) are built on the orchestrator's side (6b) and **off by default**:

Next: [part 13](downloads-a1-13.md).
