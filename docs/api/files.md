---
sidebarTitle: "Person files (v1)"
---

# Person files (v1): upload, read and delete a person's files

- **Status:** ⚠️ partial · the routes exist. A message names a file by id on the run route ([`message-parts-v1.md`](message-parts-v1.md)), behind `chat.parts` (on by default).
- **Decided in:** [ADR 0128](../architecture/09-architecture-decisions.md), amended. The first form of upload, [`attachments.md`](attachments.md), stays as it is.
- **Used by:** a chat client that attaches a file: it uploads first, then names the file by id.

The routes are the procedures `uploadFile`, `joinFile`, `readFile`, `deleteFile`, `deleteThreadFiles`, and for all files at once `listMyFiles`, `deleteMyFile` and `replaceMyFile` ([ADR 0133](../architecture/09-architecture-decisions.md)), called as `POST /rpc/procedure.<name>`. An upload is CBOR with the file as the byte string `data`; a read answers a stream of `FileFrame`.

## The rule

The orchestrator enforces every rule here. A file belongs to an **account** and a **thread**, kept under `files/<hex(sha256(account))>/<thread>/<sha256 of the content>`. The id a client uses is `file-<thread>-<sha256>` and holds no account. Every route builds the key from the caller's own account. So another person's id names nothing and answers `404`, as an id that never existed does.

An answer never holds a URL. A client reads a file by thread and hash.

## Parts

- [Upload](files/upload.md).
- [Upload in parts](files/parts.md), for a weak network.
- [Read and delete](files/read-and-delete.md).
- [All files of a person](files/all-files.md): list, remove, replace.
- [Refusals and limits](files/refusals.md).
