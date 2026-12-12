---
sidebarTitle: "Attachments (v1)"
---

# Attachments (v1): a person's file, from the browser

- **Status:** **the server half of the upload is built** (2026-11-24): the route, its checks and its tests. **The
  message side is not**: no message names an uploaded file. Its decisions and contract are written under
  [*The message side*](attachments/the-message-side-planned.md#the-message-side-planned) (2026-11-28). Of them only the **transport** to an agent is built
  ([*What of it is built*](attachments/the-message-side-planned.md#what-of-it-is-built)), and nothing switches it on. The web has no control
  (see [*What is not built*](attachments/the-message-side-planned.md#what-is-not-built)).
- **The decision is not taken.** Question 9 of
  [ADR 0067](../architecture/09-architecture-decisions.md) — "may a browser send
  files to the orchestrator?" — is **open**. This page is that question's **recommendation**: yes, same origin, at
  most 10 MiB, kept in the artifact store by hash, and **no presigned upload from the browser**. ADR 0067 says the
  work proceeds on its recommendations until the owner says otherwise, so the route exists on the recommendation and
  not on a decision. Nothing here claims the owner answered.
- **A different contract for the same store:** a file an **agent** hands over is
  [`uploads-v1.md`](uploads-v1.md) (a presigned `PUT` minted for the agent) and the agent ingest. A person's browser
  never receives a presigned URL, and never holds a store credential.
- **Decided in:** no ADR. The decisions of the message side are recorded
  [on this page](attachments/the-message-side-planned.md#five-decisions); they do not answer question 9. The store is
  [ADR 0032](../architecture/09-architecture-decisions.md); the plan and the recipe rule are
  [ADR 0067](../architecture/09-architecture-decisions.md).

::: tip A procedure since 0.33
The upload is `uploadAttachment` and the read is `readArtifact` ([ADR 0133](../architecture/09-architecture-decisions.md)): the orchestrator
serves no REST. Where this page says `POST /api/threads/{threadId}/attachments` it names the handler behind the procedure. The call is
`POST /rpc/procedure.uploadAttachment`, sent as CBOR. The rules below are the procedure's.
:::

## The rule

The **orchestrator enforces every rule of this page** (ADR 0067, rule 1). A client that checks the size, the type or
the owner is offering, not enforcing.

A file goes to the orchestrator as the argument `data` of a procedure, in the **same origin**. There is no CORS rule, no
cross-origin request and no credential in a URL. The orchestrator checks the size **before** it writes anything. It reads the type
from the bytes and hashes the content. It puts the file in the artifact store under the thread's prefix
([ADR 0032](../architecture/09-architecture-decisions.md), decision 2). It hands back only the content's hash. The file is then read
the way every file of a thread is read, under the same rule.

```mermaid
sequenceDiagram
  accTitle: Interaction: the rule
  accDescr: A sequence diagram, between Browser (same origin), uploadAttachment, Artifact store, readArtifact.
  autonumber
  participant B as Browser (same origin)
  participant R as uploadAttachment
  participant S as Artifact store
  participant F as readArtifact

  B->>R: data (CBOR bytes), mediaType, filename
  R->>R: identity, thread.write, the thread is the caller's, the size within the cap
  R->>R: the type from the bytes and the name from the header
  R->>S: put threads/{thread}/{sha256}
  S-->>R: kept
  R-->>B: {sha256, size, mediaType, filename, url}
  B->>F: threadId, sha256
  F->>F: artifact.read over the thread (the owner, and nobody else)
  F-->>B: a stream of FileFrame: the head, then the pieces
```

## The request

```
POST /rpc/procedure.uploadAttachment            Content-Type: application/cbor
{ threadId, data: <the bytes>, mediaType?, filename? }
```

| Argument | Rule |
|---|---|
| `threadId` | A thread of the caller's. Another person's thread and an id that does not parse are both `not_found` (ADR 0039: a foreign thread does not exist). |
| `data` | `Bytes`: the file, exactly as it is. **At most 10 MiB (`10 485 760` bytes), a hard ceiling.** A deployment may lower it with `artifacts.maxFileBytes` and never raise it; this procedure never reads a file over it. Send the call as CBOR, where `data` is a byte string. JSON writes `Bytes` as an array of integers, which is about four times the size. The body of `/rpc` is at most 16 MiB. |
| `mediaType` | Optional, the `Content-Type` of the old route. When it is there it must be one media type, `type/subtype`, parameters such as `; charset=utf-8` dropped and the name lower-cased; anything else is `bad_media_type`. The type the file is **kept and served as** is read from the bytes first: a declared image must agree with its magic bytes, else the file is kept as `application/octet-stream`; a generic declared type (`application/octet-stream`) gives way to the bytes' type and then to the name's extension. |
| `filename` | Optional. The name the file is served with, any text; it is cleaned as every file name is (the last path segment, no control or direction characters, trimmed, at most 255 bytes). A name that cleans to nothing is `bad_filename`. Without it the file is served as `artifact-<8 hex digits>`. |
| authentication | The caller's identity, like every procedure. Without one: `unauthenticated`. |

## The answer

The output is `Attachment` (a success carries no status of its own, and no `Location`):

```json
{"sha256": "1f0f…64 lower-case hex…",
 "size": 1234,
 "mediaType": "image/png",
 "filename": "dot.png",
 "url": "/api/threads/6a1c…/artifacts/1f0f…"}
```

| Member | Meaning |
|---|---|
| `sha256` | The content's hash: the same bytes always have this name in this thread. |
| `size` | The bytes stored. |
| `mediaType` | The type the file is kept and served as. |
| `filename` | The cleaned name, or absent when none was given. |
| `url` | The reference of the file in the thread (`/api/threads/{threadId}/artifacts/{sha256}`). It names the file and is not served: the client reads the file with `readArtifact`, by `threadId` and `sha256`. |

**The same bytes are stored once.** The key is the content's hash
([ADR 0032](../architecture/09-architecture-decisions.md), decision 2), so sending the same content
twice writes the same object and answers the same `sha256`; a retry after a lost answer is safe. Two threads keep two
objects, each under its own prefix.

## The refusals

Every refusal is an error of the status class below, whose message leads with the `code` as `<code>: <detail>`; a client acts on the `code`. The statuses are those of the class: `invalid_argument` is a 400, `not_found` a 404, `permission_denied` a 403.

| Status | `code` | When |
|---|---|---|
| `400` | `empty_body` | The body is empty: an empty file is not kept. |
| `400` | `bad_media_type` | `mediaType` is there and is not one `type/subtype`. |
| `400` | `bad_filename` | The name cleans to nothing. |
| `400` | `bad_request` | An argument that is not one (a `filename` with a control character, a `mediaType` that is no header). |
| `403` | `forbidden` | The caller's roles do not hold `thread.write` (ADR 0033). |
| `404` | — | No such thread, or not the caller's (ADR 0039). |
| `400` | `too_large` | The body is over 10 MiB (a procedure keeps no 413: it is `invalid_argument`) or the deployment's lower `artifacts.maxFileBytes`. **The store was not asked to keep anything.** |
| `503` | `attachments_unavailable` | This deployment has no artifact store (`artifacts.store` unset). |
| `503` | — | The store failed (`storage is unavailable`, with `Retry-After`): send the bytes again. |

The size is held to in this order, and **nothing is stored before every check passes**:

1. a `Content-Length` over the cap is a `413` before the body is read;
2. a body without a length is read up to the cap, and the chunk that would pass it is a `413` (a body that lies about
   its length is cut at the cap, never buffered whole);
3. the bytes are checked again in the application before the store is called.

## Who can read it

The file is read through the procedure a thread's files are served by:

```
POST /rpc/procedure.readArtifact     { threadId, sha256, download? }     answers a stream of FileFrame
```

That procedure checks what the old route checked ([ADR 0032](../architecture/09-architecture-decisions.md), decision 8):
`artifact.read` over the thread, which the thread's owner holds and nobody else does. Another person gets the same
`404` as for a file that does not exist — **uploading does not widen who can read it**. The `download` argument, the
inline types and the safe type of a file are in [`uploads-v1.md`](uploads-v1/downloads-a1.md#downloads-a1) and
[`chat.cstack`](../../orchestrator/schema/chat.cstack). Deleting the thread erases its prefix, this upload included (ADR 0043). A thread idle past `retention.filesDays` loses its files too, and `readArtifact` then answers `file_erased` for them ([ADR 0094](../architecture/09-architecture-decisions.md)). The key is
per thread and content: one thread can never read another's file by its hash.

## Client recipe

Same origin, no CORS, no presigned URL. The name goes in `Content-Disposition`, so it is never in the request line and
never in the orchestrator's log; a client that has no name sends no header.

A first-party client uses the generated one (`orch-sdk`, or the TypeScript client of `cratestack generate-typescript`), which writes CBOR.
A client of another language sends the call as CBOR by hand:

```ts [uploadAttachment.ts]
import { encode, decode } from "cborg";

async function uploadAttachment(threadId: string, file: File) {
  const response = await fetch("/rpc/procedure.uploadAttachment", {
    method: "POST",
    headers: { "content-type": "application/cbor", accept: "application/cbor" },
    body: encode({
      threadId,
      data: new Uint8Array(await file.arrayBuffer()),
      ...(file.type ? { mediaType: file.type } : {}),
      ...(file.name ? { filename: file.name } : {}),
    }),
    credentials: "same-origin",
  });
  const answer = decode(new Uint8Array(await response.arrayBuffer())) as Record<string, unknown>;
  if (!response.ok) {
    throw new Error(String(answer.message)); // "<code>: <detail>"
  }
  return answer as {
    sha256: string;
    size: number;
    mediaType: string;
    filename?: string;
    url: string;
  };
}
```

Check the size on the client only to spare the upload (`file.size > 10 * 1024 * 1024`); the server refuses it anyway,
with the deployment's own cap.

## More of this page

These sections are on pages of their own:

- [The message side (planned)](attachments/the-message-side-planned.md#the-message-side-planned)
- [What is not built](attachments/the-message-side-planned.md#what-is-not-built)
