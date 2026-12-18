# orch-artifacts-s3

`ArtifactStore` over an S3 bucket is the production store. It works with AWS S3 or any server speaking its API (MinIO, Ceph, Cloudflare R2). It is an adapter of the `ArtifactStore` port in [`orch-ports`](../ports/README.md) ([ADR 0032](../../../docs/architecture/09-architecture-decisions.md), [ADR 0009](../../../docs/architecture/09-architecture-decisions.md)). The files an agent hands over are kept by the hash of their content and the event log keeps only the reference. For development and one node use [`orch-artifacts-fs`](../artifacts-fs/README.md).

A thin layer over the S3 backend of [`object_store`](https://crates.io/crates/object_store) 0.14.2 (Apache Arrow's; verified 2026-10-02). Only the [binary](../../bin/orchestrator/README.md) depends on it, behind feature `artifacts-s3` (default on), and builds it from `artifacts.s3.*` when `artifacts.store` is `s3`.

**Build cost.** `object_store` is built with `default-features = false, features = ["aws"]`: the S3 backend and none of the local file system, Azure, Google Cloud or plain HTTP. It uses the workspace's `reqwest` 0.13 and `aws-lc-rs`, so there is still one TLS stack. The lock file gains six crates (`object_store`, `crc-fast`, `humantime`, `itertools` 0.15, `quick-xml` 0.41, `spin` 0.10). A cold `cargo check -p orch-artifacts-s3` took 14 s on a built workspace. A build that does not want it drops the feature (`--no-default-features`), and a configuration asking for `store: s3` then exits 78.

- [API at a glance](docs/api.md)
- [Person's files](docs/person-files.md)
