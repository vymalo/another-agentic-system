# Scan and migrate

**`FsArtifacts::scan().await -> Result<Scan, ScanError>`** lists the directory's files. It reads names and file types only and follows nothing; a root with no `threads` directory holds nothing.

- `Scan.keys`: every `threads/<uuid>/<sha256>` with its meta beside it, in key order.
- `Scan.ignored`: what else is there that is not a store file (`Temporary`, `NoMeta`, `NoBytes`, `NotADirectory`, `Unrecognized`).
- `Scan.unreadable`. What a migration cannot pass over. A link, a directory or a special file where the store keeps a file. Also a thread's directory, or `threads` itself, that is a link (`Unreadable { path, reason }`).

**`migrate(&fs, &to, Options { dry_run, max_file_bytes }, observe).await -> Result<Report, ScanError>`** moves the files into any `ArtifactStore`.

- `Outcome`: `Uploaded`, `Skipped`, `WouldUpload`, `Failed`. `Failure { key, kind: FailureKind, reason }`.
- `Report`: `is_complete()` (at least one file and nothing wrong), `is_clean()` (nothing wrong), `is_empty()` (no file). `MAX_CONSECUTIVE_TARGET_FAILURES` bounds a run against a dead target.
- The command is `orchestrator artifacts migrate` ([binary](../../../bin/orchestrator/README.md)).
