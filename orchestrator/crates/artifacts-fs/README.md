# orch-artifacts-fs

`ArtifactStore` over a directory is the store for development and a single node. It is an adapter of the `ArtifactStore` port in [`orch-ports`](../ports/README.md) ([ADR 0032](../../../docs/architecture/09-architecture-decisions.md), [ADR 0009](../../../docs/architecture/09-architecture-decisions.md)). Files an agent hands over are kept by the hash of their content and the event log keeps only the reference. Only the [binary](../../bin/orchestrator/README.md) depends on it, behind feature `artifacts-fs` (default on), built from `artifacts.fs.root` when `artifacts.store` is `fs`. The production store is [`orch-artifacts-s3`](../artifacts-s3/README.md).

**Every role of a deployment must see the same directory** (the worker that ingests a file and the control plane that serves it). One machine, or a volume all mount. Anything else needs S3.

| Item | What |
|---|---|
| `FsArtifacts::open(root).await -> Result<_, OpenError>` | creates the root and parents (mode `0700`) if missing, then writes and removes a probe file, so an unusable root is found at startup. Cheap to clone |
| `FsArtifacts::root()` | the directory |
| `FsArtifacts::open_read_only(root)` | opens an existing directory writing nothing (no probe), so a read-only volume works; a write fails like a write to a read-only disk (`Unavailable`). For a migration |
| `OpenError` | `cannot use <path> as the artifact root: <io error>`: the only error that shows a path (it goes to the operator's log) |

- [`ArtifactStore` and `PersonFiles`](docs/store.md)
- [Scan and migrate](docs/migrate.md)
