# Files are procedures

Since 0.33 ([ADR 0133](../../../../docs/architecture/09-architecture-decisions.md)): `exportThread`, `readArtifact`, `readSharedArtifact`, `readPublicSharedArtifact`, `uploadAttachment`, `uploadFile`, `joinFile`, `readFile`, `deleteFile`, `deleteThreadFiles`, `listMyFiles`, `deleteMyFile`, `replaceMyFile`. Handlers: `src/export.rs`, `artifacts.rs`, `attachments.rs`, `files.rs`, `my_files.rs`. A file leaves as a stream of `FileFrame` and arrives as `Bytes`. `orch-app` decides permission, owner, size and type. Contracts: [`files.md`](../../../../docs/api/files.md), [`attachments.md`](../../../../docs/api/attachments.md).

`listThreadArtifacts` lists the files a thread's log names, with versions ([contract](../../../../docs/api/artifact-versions-v1.md)); `App::thread_artifacts` folds the log.

