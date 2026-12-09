---
sidebarTitle: "Person files (v1)"
---

# Person files (v1): upload, read and delete a person's files

::: tip Procedures since 0.33
The four routes are `uploadFile`, `readFile`, `deleteFile` and `deleteThreadFiles` ([ADR 0133](../architecture/09-architecture-decisions.md)):
the orchestrator serves no REST. `POST /api/files/{threadId}` below names the handler behind `uploadFile`. A call is
`POST /rpc/procedure.<name>`. An upload is sent as CBOR, with the file as the byte string `data`. A read answers a stream of
`FileFrame` (the head, then the pieces). A success has no status of `201` or `204`.
:::

- **Status:** ⚠️ partial · The routes exist. A message names a file by id on the run route ([`message-parts-v1.md`](message-parts-v1.md)), behind `chat.parts`, which is on by default.
- **Decided in:** [ADR 0128](../architecture/09-architecture-decisions.md), amended. The first form of a person's
  upload, [`attachments.md`](attachments.md), stays as it is and nothing in this wave uses it.
- **Used by:** a chat client that attaches a file to a message. It uploads first, then names the file by id.

## The rule

The orchestrator enforces every rule on this page. A client that checks the size or the type is offering, not enforcing.

A file belongs to an **account** and a **thread**. The orchestrator keeps it under the key
`files/<hex(sha256(account))>/<thread>/<sha256 of the content>`. The id a client uses is `file-<thread>-<sha256>`.
The id holds no account. Every route builds the key from the caller's own account. So an id that belongs to another
person names nothing, and the answer is `404`, the same as for an id that never existed.

An answer never holds a URL. A client reads a file by its thread and its hash, with the procedures below.

## Upload

```
POST /rpc/procedure.uploadFile        Content-Type: application/cbor
{ threadId, data: <the bytes>, mediaType?, filename? }
```

| Part | Rule |
|---|---|
| `threadId` | A thread of the caller's, or a thread this orchestrator does not hold. A device keeps its own threads, so an unknown id is accepted. A thread of another person is `404`. |
| `data` | The bytes, as `Bytes` (a CBOR byte string; JSON writes an array of integers). At most 10 MiB, a hard ceiling. A deployment may lower it with `artifacts.maxFileBytes` and never raise it. The orchestrator checks the size before it puts anything. |
| `mediaType` | Optional (the `Content-Type` of the old route). It must be one `type/subtype`, else `400 bad_media_type`. It is a hint only: the type is read from the bytes. |
| `filename` | Optional (the `filename` of its `Content-Disposition`). It is cleaned to one plain name. A name that cleans to nothing is `400 bad_filename`. |
| authentication | The caller's identity, like every procedure. Without one: `unauthenticated`. |
| permission | `thread.write`. |

### The type comes from the bytes

The client's type never decides.

- An image is the image its first bytes say.
- A PDF is a file that starts with `%PDF-`.
- Text is bytes that are UTF-8 with no NUL byte. It is `text/plain`, or `text/markdown` or `text/csv` when the client or
  the file name says so. It is `application/json` when it parses as JSON and the client or the name said so.
- Anything else is `application/octet-stream`, whatever the client declared.

A script sent as `application/pdf` is plain text. A binary sent as `image/png` is `application/octet-stream`.

### The answer

The output is `PersonFile`:

```json
{"fileId": "file-6a1c…-1f0f…",
 "sha256": "1f0f…64 lower-case hex…",
 "size": 1234,
 "mediaType": "image/png",
 "filename": "dot.png"}
```

The same bytes sent twice to one thread are one file with one id. A retry after a lost answer is safe.

## Read

```
POST /rpc/procedure.readFile     { threadId, sha256 }     answers a stream of FileFrame
```

This sends the caller's own file, so a bubble on another device can show it. It needs `thread.read`. The answer starts with a `head` item:
`mediaType` (the kept type), `contentDisposition` (`attachment`), `cacheControl` (`private, no-store`) and `size`. The pieces of the
file follow as `data` items, each at most 256 KiB. A stream that ends with an error item is not the whole file.

A hash that is not 64 lower-case hexadecimal digits is `400`. A file that is not the caller's, or not there, is `404`.

## Delete

```
POST /rpc/procedure.deleteFile            { threadId, sha256 }     one file; thread.write
POST /rpc/procedure.deleteThreadFiles     { threadId }             every file the caller put in the thread; thread.delete
```

Both answer `{}`, and removing what is not there answers `{}` too. A thread of another person is `404`.

Use the first to take a file out of a draft. Use the second for a thread the orchestrator does not hold. A message that
already names a deleted file then names nothing, and a later send of it fails.

## What else removes files

| Event | What happens to the files |
|---|---|
| The caller deletes a thread | The files of that thread, and of the edits and child sessions deleted with it, go with it. |
| The retention sweep deletes a thread | The same. |
| A person's account is erased | The erase calls `erase_person_files`, which removes every file of that account and no other. |
| A thread is forked | Each file the copied messages name is copied to the fork's own thread, for the person who forks. The fork reads it as the parent did. |

The orchestrator keeps a file until its thread is deleted. A file uploaded and never sent stays until then.

## The refusals

Every refusal is an RFC 9457 problem. A client acts on `code`.

| Status | `code` | When |
|---|---|---|
| `400` | `empty_body` | The body is empty. |
| `400` | `bad_media_type` | `Content-Type` is not one `type/subtype`. |
| `400` | `bad_filename` | The name is not usable. |
| `400` | — | The hash is not 64 lower-case hexadecimal digits. |
| `401` | — | No identity. |
| `403` | `forbidden` | The caller's roles lack the permission the route names. |
| `404` | — | No such thread or file, or not the caller's. |
| `400` | `too_large` | The file is over 10 MiB or the deployment's lower cap (a procedure keeps no 413: it is `invalid_argument`). Nothing was put. |
| `503` | `attachments_unavailable` | The deployment keeps no files. |
| `503` | — | The store failed. Send the request again. |

## Limits of a message

These limits are not enforced by these routes. They belong to the message that names the files.

- At most 10 files in a message.
- At most 10 MiB for each file.
- At most 100 MiB for the files of one message.
