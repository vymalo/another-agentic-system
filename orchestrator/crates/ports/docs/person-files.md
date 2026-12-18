# `PersonFiles`

Files a person attaches, apart from `ArtifactStore` (an agent's files). Calls: `put`, `head`, `get` (with a `max`), `delete`, `copy` to another thread, `delete_thread`, `delete_account`, `account_bytes`.

- Key `PersonFileKey`: `files/<hex(sha256(account id))>/<thread>/<sha256>`, built from an `AccountSegment` and a `FileId` (`file-<thread>-<sha256>`, which names no account). Errors are `ArtifactError`.
- `NoPersonFiles` refuses (`NotConfigured`); `MemoryPersonFiles`; `person_files_conformance!`. 
- In `Ports` as `Files` (`PortSet`'s tenth parameter `F`, default `NoPersonFiles`). Adapters: `FsPersonFiles`, `S3PersonFiles`.
