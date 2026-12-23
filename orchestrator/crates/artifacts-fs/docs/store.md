# `ArtifactStore` and `PersonFiles` over a directory

**`impl ArtifactStore for FsArtifacts`:** `put`, `get`, `delete`, `copy`, `delete_prefix` as the port says; `list_older` for the orphan sweep ([ADR 0094](../../../../docs/architecture/09-architecture-decisions.md)). It has no `has_lifecycle_rule`: a directory has no bucket, so it answers `Unsupported` and `retention.files: bucket` never starts on it.

- `list_older` reads the modification time of the meta file, because a copy is a hard link whose bytes keep their source's age.
- `delete_prefix_older`, for the file age sweep, reads the same time.
- A put of content the directory already holds writes nothing, so it keeps the first time.
- The sweep leaves the objects of a thread whose job runs.

**`FsPersonFiles::of(&fs)`** implements `PersonFiles` ([ADR 0128](../../../../docs/architecture/09-architecture-decisions.md)) in the root `fs` already uses.

- A file is `<root>/files/<hex(sha256(account id))>/<thread>/<sha256>` with its meta beside it, written as an artifact is (atomic, mode `0600`).
- A read hashes what it read; bytes that miss the key are `Corrupt`.
- A copy is a hard link. `delete_thread` and `delete_account` each remove one directory built from the account segment and the thread alone. `account_bytes` sums the sizes of hash-named files under the account's directory.
- The binary builds it beside the artifact store (`ConfiguredFiles`); `/api/files/...` calls it.
