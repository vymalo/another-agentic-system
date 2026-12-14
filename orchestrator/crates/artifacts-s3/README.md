# orch-artifacts-s3

`ArtifactStore` over an S3 bucket: AWS S3 or any server that speaks its API (MinIO, Ceph, Cloudflare R2, and so on).
The production store.

## Where it sits

An **adapter** of the `ArtifactStore` port in [`orch-ports`](../ports/README.md)
([ADR 0032](../../../docs/architecture/09-architecture-decisions.md),
[ADR 0009](../../../docs/architecture/09-architecture-decisions.md)): the files an agent hands over are
kept here by the hash of their content, and the event log keeps only the reference. It is a thin layer over the S3
backend of the [`object_store`](https://crates.io/crates/object_store) crate (0.14.2, Apache Arrow's; *verified
2026-10-02* on crates.io and by reading its manifest). Only the binary ([`orchestrator`](../../bin/orchestrator/README.md))
depends on it, behind the Cargo feature `artifacts-s3` (on by default), and builds it from `artifacts.s3.*` when
`artifacts.store` is `s3`. The store for development and one node is [`orch-artifacts-fs`](../artifacts-fs/README.md).

## Build cost

`object_store` is built with `default-features = false, features = ["aws"]` (workspace `Cargo.toml`): the S3 backend,
and none of the local file system, Azure, Google Cloud or plain HTTP. It uses the workspace's `reqwest` 0.13 and
`aws-lc-rs`, the TLS backend this process already has, so there is still one TLS stack. The lock file gains six crates:
`object_store`, `crc-fast`, `humantime`, `itertools` 0.15, `quick-xml` 0.41 and `spin` 0.10 (`hyper`, `base64` 0.23, `rand`
0.10, `md-5`, `chrono` and the rest were in it already). A cold `cargo check -p orch-artifacts-s3` took 14 seconds on top of
a built workspace. A build that does not want it takes the feature off (`--no-default-features`, then the features it
wants), and a configuration that asks for `store: s3` then exits 78.

## API at a glance

| Item | What |
|---|---|
| `S3Artifacts::new(S3Config) -> Result<S3Artifacts, BuildError>` | builds the store; it does not connect (a control plane starts without waiting for the bucket, and an unreachable bucket is found by the first call). Installs the `rustls` crypto provider if none is installed. Cheap to clone |
| `S3Config::new(bucket)` | `.with_region(r)` (default `us-east-1`, what compatible servers expect), `.with_endpoint(url)` (a server other than AWS: the bucket is then in the path, `<endpoint>/<bucket>/<key>`; `http://` is allowed), `.with_public_endpoint(url)` (the host of every **presigned** URL: the one agents reach the bucket at, when it is not the Service this process reaches it at; without one nothing is presigned), `.with_prefix(p)` (keys go under `p/`; one bucket for several deployments), `.with_credentials(access_key_id, secret_access_key)` (`SecretString`s; **required**), `.with_timeout(d)` (one request, default 60 s). `Debug` shows `<redacted>` for the credentials |
| `BuildError::Config(text)` | no credentials, or a configuration the library refuses; the text never holds a credential |
| `impl ArtifactStore for S3Artifacts` | `put`, `get`, `delete`, `copy` and `delete_prefix` as the port says, `list_older` for the orphan sweep ([ADR 0094](../../../docs/architecture/09-architecture-decisions.md), a listing of `threads/` from S3's `start-after` that keeps the objects whose `LastModified` is before the age and names nothing else), `has_lifecycle_rule` for `retention.files: bucket` (one signed `GET` of the bucket with the `lifecycle` subresource: it says whether an `Enabled` rule exists and reads nothing else; a bucket with no configuration is `false`, a refused read is `Unauthenticated`), and the optional calls of [ADR 0058](../../../docs/architecture/09-architecture-decisions.md): `can_presign` (a public endpoint is set), `presign_put`, `presign_get`, `head` and `read_prefix`, below |
| `S3PersonFiles::new(config)` and `S3PersonFiles::of(artifacts)` | `PersonFiles` ([ADR 0128](../../../docs/architecture/09-architecture-decisions.md), amended) in the same bucket, with the same client, credentials and prefix. A file is the object `[<prefix>/]files/<hex(sha256(account id))>/<thread>/<sha256>`, kept with its media type, its hash and its file name, as an artifact is. A read refuses a file over the caller's `max` before it reads the body. It hashes what it read, and bytes that miss the key are `Corrupt`. A copy is one `CopyObject`. `delete_thread` and `delete_account` list one prefix and delete what is there. `account_bytes` lists the account's prefix and sums the object sizes. The `orchestrator` binary builds it beside the artifact store (`ConfiguredFiles`) and the routes `/api/files/...` call it. Tests: `person_files_conformance!` against the stub (and against `ORCH_TEST_S3_URL` when set), and the adapter's own cases |

## See also

[`orch-ports`](../ports/README.md), [`orch-artifacts-fs`](../artifacts-fs/README.md),
[`orchestrator`](../../bin/orchestrator/README.md).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- How a file is kept
- Presigned uploads (`uploads/v1`) and downloads (A1)
- Tests
