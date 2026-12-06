---
sidebarTitle: "Person files (v1)"
---

# Person files (v1): upload, read and delete a person's files

- **Status:** ⚠️ partial · The routes exist. A message names a file by id on the run route ([`message-parts-v1.md`](message-parts-v1.md)), behind `chat.parts`, which is off by default.
- **Decided in:** [ADR 0128](../architecture/09-architecture-decisions.md), amended. The first form of a person's
  upload, [`attachments.md`](attachments.md), stays as it is and nothing in this wave uses it.
- **Used by:** a chat client that attaches a file to a message. It uploads first, then names the file by id.

## The rule

The orchestrator enforces every rule on this page. A client that checks the size or the type is offering, not enforcing.

A file belongs to an **account** and a **thread**. The orchestrator keeps it under the key
`files/<hex(sha256(account))>/<thread>/<sha256 of the content>`. The id a client uses is `file-<thread>-<sha256>`.
The id holds no account. Every route builds the key from the caller's own account. So an id that belongs to another
person names nothing, and the answer is `404`, the same as for an id that never existed.

An answer never holds a URL. A client reads a file by its thread and its hash, on the routes below.

## Upload

```
POST /api/files/{threadId}
Content-Type: <the media type the client declares>            (optional, a hint)
Content-Disposition: attachment; filename="<the file name>"  (optional)
<the bytes, and nothing else>
```

| Part | Rule |
|---|---|
| `{threadId}` | A thread of the caller's, or a thread this orchestrator does not hold. A device keeps its own threads, so an unknown id is accepted. A thread of another person is `404`. |
| body | The bytes. At most 10 MiB, a hard ceiling. A deployment may lower it with `artifacts.maxFileBytes` and never raise it. The orchestrator checks the size before it puts anything. |
| `Content-Type` | Optional. It must be one `type/subtype`, else `400 bad_media_type`. It is a hint only: the type is read from the bytes. |
| `Content-Disposition` | Optional. Its `filename` is cleaned to one plain name. A name that never closes, or cleans to nothing, is `400 bad_filename`. |
| authentication | The caller's identity, like every route. Without one: `401`. |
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

`201 Created`, and:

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
GET /api/files/{threadId}/{sha256}
```

This sends the caller's own file, so a bubble on another device can show it. It needs `thread.read`. The answer is the
bytes with the kept `Content-Type`, `Content-Disposition: attachment`, `X-Content-Type-Options: nosniff`, a
`Content-Security-Policy` of `default-src 'none'; sandbox` and `Cache-Control: private, no-store`.

A hash that is not 64 lower-case hexadecimal digits is `400`. A file that is not the caller's, or not there, is `404`.

## Delete

```
DELETE /api/files/{threadId}/{sha256}     one file; thread.write
DELETE /api/files/{threadId}              every file the caller put in the thread; thread.delete
```

Both answer `204`, and removing what is not there is `204` too. A thread of another person is `404`.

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
| `413` | `too_large` | The body is over 10 MiB or the deployment's lower cap. Nothing was put. |
| `503` | `attachments_unavailable` | The deployment keeps no files. |
| `503` | — | The store failed. Send the request again. |

## Limits of a message

These limits are not enforced by these routes. They belong to the message that names the files.

- At most 10 files in a message.
- At most 10 MiB for each file.
- At most 100 MiB for the files of one message.
