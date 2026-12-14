# orch-artifacts-fs

`ArtifactStore` over a directory: the store for development and for a single node.

## Where it sits

An **adapter** of the `ArtifactStore` port in [`orch-ports`](../ports/README.md)
([ADR 0032](../../../docs/architecture/09-architecture-decisions.md),
[ADR 0009](../../../docs/architecture/09-architecture-decisions.md)): the files an agent hands
over are kept here by the hash of their content, and the event log keeps only the reference. Only the binary
([`orchestrator`](../../bin/orchestrator/README.md)) depends on it, behind the Cargo feature `artifacts-fs` (on by
default), and builds it from `artifacts.fs.root` when `artifacts.store` is `fs`. The production store is
[`orch-artifacts-s3`](../artifacts-s3/README.md).

**Every role of a deployment must see the same directory** (the worker that ingests a file and the control plane that
serves it): one machine, or a volume that all of them mount. Anything else needs the S3 store.

## API at a glance

| Item | What |
|---|---|
| `FsArtifacts::open(root).await -> Result<FsArtifacts, OpenError>` | creates the root and its parents (mode `0700`) when they are not there, and writes and removes a probe file in it, so a root that cannot be used is found at startup and not when the first file is shared. Cheap to clone |
| `FsArtifacts::root()` | the directory |
| `OpenError` | `cannot use <path> as the artifact root: <io error>`: the only error that shows a path (it goes to the operator's log; `ArtifactError`s never show one) |
| `FsArtifacts::open_read_only(root).await -> Result<FsArtifacts, OpenError>` | opens an **existing** directory without writing anything: no directory is made and no probe file is written, so a volume mounted read-only works. The root must be a readable directory; a call that writes fails like a write to a read-only disk (`Unavailable`). For a migration |
| `FsArtifacts::scan().await -> Result<Scan, ScanError>` | the files of the directory: every `threads/<uuid>/<sha256>` with its meta beside it (`Scan.keys`, in key order), what else is there that is not a file of the store (`Scan.ignored`: `Temporary`, `NoMeta`, `NoBytes`, `NotADirectory`, `Unrecognized`), and what the migration **cannot pass over** (`Scan.unreadable`: a link, a directory or a special file where the store keeps a file, a thread's directory or `threads` itself that is a link: `Unreadable { path, reason }`). Reads names and file types only and follows nothing; a root with no `threads` directory holds nothing |
| `migrate(&fs, &to, Options { dry_run, max_file_bytes }, observe).await -> Result<Report, ScanError>` | moves the files into **any** `ArtifactStore`, [below](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/crates/artifacts-fs/README.md#moving-a-directory-into-another-store); `Outcome` (`Uploaded`, `Skipped`, `WouldUpload`, `Failed`), `Failure { key, kind: FailureKind, reason }`, `Report` (`is_complete()`: at least one file and nothing wrong; `is_clean()`: nothing wrong; `is_empty()`: no file), `MAX_CONSECUTIVE_TARGET_FAILURES` |
| `impl ArtifactStore for FsArtifacts` | `put`, `get`, `delete`, `copy` and `delete_prefix` as the port says, `list_older` for the orphan sweep, and no `has_lifecycle_rule` (a directory has no bucket: it answers `Unsupported`, so `retention.files: bucket` never starts on it) ([ADR 0094](../../../docs/architecture/09-architecture-decisions.md)). It reads the modification time of the meta file, because a copy is a hard link whose bytes keep the age of their source. A put of content the directory already holds writes nothing, so it keeps the first time; the sweep leaves the objects of a thread whose job runs |
| `FsPersonFiles::of(&fs)` | `PersonFiles` ([ADR 0128](../../../docs/architecture/09-architecture-decisions.md), amended) in the root `fs` already uses. A file is `<root>/files/<hex(sha256(account id))>/<thread>/<sha256>` with its meta beside it, written as an artifact is (atomic, mode `0600`). A read hashes what it read, and bytes that miss the key are `Corrupt`. A copy is a hard link. `delete_thread` and `delete_account` each remove one directory built from the account segment and the thread alone. `account_bytes` sums the sizes of the hash-named files under the account's directory. The `orchestrator` binary builds it beside the artifact store (`ConfiguredFiles`) and the routes `/api/files/...` call it |

## See also

[`orch-ports`](../ports/README.md), [`orch-artifacts-s3`](../artifacts-s3/README.md),
[`orchestrator`](../../bin/orchestrator/README.md).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- Layout and guarantees
- Moving a directory into another store
- Tests
