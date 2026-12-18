# A2A extension: uploads (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/uploads/v1`
- **Status:** ⚠️ partial · **accepted as a design (2026-10-11); the orchestrator's side is built (step 6a, 2026-10-14; the downloads' redirect, step 6b, 2026-10-14) and proven on mocks; the S3 adapter's own cases were also run against a local RustFS (2026-10-14), not the whole chain and no live agent.** What is built:
  the tool, the extension on the card and in the message, the ingest of the reference, the S3 store's presigned `PUT` and `HEAD`, the keys
  `artifacts.upload.*` and `artifacts.s3.publicEndpoint`; and, for downloads, the S3 store's presigned `GET`, the three file routes' `302` to it, and the keys `artifacts.s3.downloads` (opt-in) and
  `artifacts.s3.presignTtlSecs` (A1, [below](uploads-v1/downloads-a1.md#downloads-a1)). The chart's public files host and its `NetworkPolicy` (step 6c, 2026-10-14) are built, off by default, and were run against a local RustFS (not through Traefik): see
  [*What is left*](uploads-v1/downloads-a1-10.md#what-is-left) and the verified section of 2026-10-14. What is not: the rollout (A5), the web's upload surface and its policy for the files
  host (A3, stopped by the owner on 2026-10-13: backend only), the orphan sweep (open question 46), and
  adam-rs's client side. Where the build departs from the first text of this page, the section says so (*As built*). It needs the S3 store with a
  public files host ([ADR 0032](../architecture/09-architecture-decisions.md), its amendments of 2026-10-09 and 2026-10-11).
- **Decided in:** [ADR 0058](../architecture/09-architecture-decisions.md) and its amendment
  of 2026-10-11; the optional-extension pattern is [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** the orchestrator, which also serves the tool. **Used by:** agents that make files larger than the A2A message can carry
  (adam-rs needs a client side: a `share_file` that asks for a slot past its inline cap).
- All extensions in one table: [`extensions.md`](extensions.md).

## Purpose

A file reaches a thread today as an A2A artifact whose part holds the bytes (`raw`, base64 inside the message), at most
`artifacts.maxFileBytes` (10 MiB) ([ADR 0032](../architecture/09-architecture-decisions.md)). A report of 30 MB or a recording does not
fit, and it should not cross the message, the agent's journal and the worker's memory at all.

So the agent asks the orchestrator for **one presigned `PUT`** for the file it has, sends the bytes straight to the bucket, and hands back a reference. The agent
never holds a store credential. The orchestrator never receives the bytes. An agent that does not list the extension, and a deployment whose store cannot presign
(the directory store), are unchanged: `raw` stays the way.

## Who does what

| Part | Does |
|---|---|
| **Agent** | Lists the extension. When a message activated it: asks for a slot with `request_upload`, `PUT`s the bytes to the URL with the signed headers, and names the `uploadId` in its artifact. |
| **Orchestrator** | Activates the extension only when the live card lists it, the thread-tools grant exists and the store can presign. Checks the limits and signs the URL (`request_upload`). Before it commits, checks the object (`HEAD`, the first bytes), then logs `artifact{file}` as for any file. |
| **Bucket** | Takes the `PUT` only if the signature, the key, the method and the signed headers match. Refuses bytes that do not match the signed checksum (*verified 2026-10-14* for RustFS). It does **not** hold the agent to the size it declared: `content-length` cannot be signed, so the orchestrator checks the size after the fact (section 6). |

## The flow

```mermaid
sequenceDiagram
  accTitle: Interaction: A2A extension
  accDescr: A sequence diagram, between Orchestrator (message), Agent (card lists uploads/v1), Thread tools (orchestrator), Bucket, at the public files host, Dispatcher (orchestrator), Event log.
  autonumber
  participant O as Orchestrator (message)
  participant A as Agent (card lists uploads/v1)
  participant T as Thread tools (orchestrator)
  participant S as Bucket, at the public files host
  participant D as Dispatcher (orchestrator)
  participant L as Event log

  O->>A: message, A2A-Extensions: uploads/v1 and thread-tools/v1, metadata {maxBytes, ttlSecs}
  A->>T: tools/call request_upload {filename, mediaType, size, sha256}
  T->>T: caller main, a store that presigns, the task is not over, size within maxBytes, the job's count and bytes, then the live card
  T-->>A: {uploadId, url, method PUT, headers, expiresAt}
  A->>S: PUT url, the signed headers, the bytes
  S-->>A: 200 (a body that does not match the signed checksum is refused)
  A-->>D: artifact, a data part with filename, mediaType and metadata {uploadId}, no bytes
  D->>D: uploadId is the MAC the tool issued for this thread and job
  D->>S: HEAD the key (size, checksum), the object hashed when the store gives none, then a ranged GET of the first bytes
  D->>L: artifact{file:{sha256, size, filename}}
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: A2A extension
  [*] --> Refused: too large, over the job's limits, no store that presigns, an asked agent
  [*] --> Issued: request_upload accepted
  Issued --> Uploaded: the agent's PUT (the URL works until it expires)
  Issued --> Expired: no PUT before expiresAt
  Uploaded --> Referenced: the artifact names the uploadId and the object is as declared
  Uploaded --> Rejected: not as declared or over a limit, an error event says the file could not be kept; the object is deleted unless a file of the thread uses its key
  Uploaded --> Unreferenced: never named, left to the orphan sweep (open question 46, not built)
  Refused --> [*]
  Expired --> [*]
  Referenced --> [*]
  Rejected --> [*]
  Unreferenced --> [*]
```

A `PUT` can be repeated while the URL lives (S3 has no single-use URL). The key is the content's hash and the checksum is signed, so a repeat writes the same bytes.

The same two diagrams, with the code that draws each edge, are in [`orchestrator.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/orchestrator.md#uploads-adr-0058).

## 1. The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/uploads/v1",
 "description": "Uploads large files to the bucket by a presigned URL the thread tools give.",
 "required": false}
```

Listed exactly (no other version, no trailing slash, no other case). No `params`. The card must also list [`thread-tools/v1`](thread-tools-v1.md): the tool is on its endpoint,
and a card that lists `uploads/v1` alone is read as listing neither.

## 2. Activation

The orchestrator names the URI in the `A2A-Extensions` header and in `message.extensions` of a `SendStreamingMessage` **only when** all hold:

- the live card (read for this very message) lists `uploads/v1` and `thread-tools/v1`;
- the request belongs to a thread and carries the thread-tools grant, for the thread's addressed agent (`caller: main`);
- the store can presign (`artifacts.store: s3` with `artifacts.s3.publicEndpoint`) and `artifacts.upload.maxBytes` is set.

*As built:* the grant is minted for the thread's addressed agent only, by the delegation and by a steer; an agent that is **asked** (`ask_agent`) is given the thread's grant
without the offer, so it is never told the limits and its card is not even read for it.

The message metadata under the URI then holds the limits:

```json
{"https://agents.vymalo.com/a2a/extensions/uploads/v1": {"maxBytes": 1073741824, "ttlSecs": 300}}
```

| Member | Meaning |
|---|---|
| `maxBytes` | The most one file may be. The agent should not ask for more. |
| `ttlSecs` | How long a slot's URL works. The agent should upload at once. |

A message that does not activate the extension is the message it is today. An agent MUST NOT call `request_upload` unless a message activated the extension.

## 3. The tool `request_upload`

On the thread-tools endpoint ([`thread-tools-v1.md`](thread-tools-v1.md)), authenticated by the thread's token like every tool there. The caller must be `main`: the
orchestrator keeps no file of an asked agent ([`thread-tools-v1.md`](thread-tools-v1/ask-agent.md#ask_agent)).

**Input** (all required):

| Member | Meaning |
|---|---|
| `filename` | A name, cleaned as for any file (no separator, no control or direction character, 255 bytes). |
| `mediaType` | The type the agent declares. The dispatcher sniffs it again, as for `raw`. |
| `size` | Bytes, an integer from 1 to `maxBytes`. |
| `sha256` | The content's hash, 64 lower-case hexadecimal characters. It is the key: `threads/<thread>/<sha256>`. |

**Result** (`structuredContent`, and the same JSON as text):

```json
{"uploadId": "<kid>.<payload>.<mac>", "url": "https://agentic-files.example/artifacts/threads/<thread>/<sha256>?X-Amz-...",
 "method": "PUT",
 "headers": {"content-type": "<mediaType>", "x-amz-checksum-sha256": "<the digest, base64>",
             "x-amz-meta-sha256": "<the digest, hex>", "x-amz-meta-filename": "<the cleaned name, percent-encoded>"},
 "expiresAt": "2026-10-11T12:05:00Z"}
```

The agent must send `method`, `url` and **every** header in `headers`, with these values, and the bytes. A request that differs in a signed part is refused by the bucket.
`uploadId` is a MAC (HMAC-SHA-256 with the thread-tools key) over the thread, the job, the hash, the size, the type and the expiry, so the dispatcher checks it with no table and
the orchestrator stays stateless. The host in `url` is `artifacts.s3.publicEndpoint`, whether the agent is inside the cluster or outside.

*As built:*

- **The id carries its claims.** The artifact part holds neither the hash nor the size, so a bare MAC could not be checked without a table. The id is
  `<kid>.<base64url(JSON {t: thread, j: job, h: sha256, s: size, m: type, e: expiry in seconds})>.<base64url(HMAC-SHA-256)>`, with the MAC over `"uploads/v1\n<kid>.<payload>"`
  under the thread-tools key the `kid` names (so a rotation reads old ids, and a token of the thread tools is never an id: the domain line differs). At most 1024 bytes;
  `crates/thread-token/tests/upload.rs` pins a vector computed outside Rust.
- **Four signed headers, not two.** `content-type` and `x-amz-checksum-sha256` (the base64 form S3 defines) as written above, and `x-amz-meta-sha256` and `x-amz-meta-filename`, so that an
  uploaded object reads back with the metadata of a file the orchestrator put itself (ADR 0032). The agent sends all four, with these values.
- **`mediaType` is normalised** to `type/subtype` in lower case (parameters dropped) and, for an image, to the one spelling in use (`image/jpg` and `image/pjpeg` are `image/jpeg`, `image/svg` is
  `image/svg+xml`: the same table the ingest sniffs with, so that an honest file is not refused for the spelling it was asked in); that is the type signed, stored and served.
- **The checks run in this order** (cheap and local first; the card is a call to the agent): the caller is the addressed agent, the deployment offers uploads and the store presigns, the task is not over, the size is within
  `maxBytes`, the job has room (the message names the configured limits), and last the live card lists both extensions.
- **The live card is read** when the tool is listed and when it is called (never cached): `tools/list` offers `request_upload` to the thread's addressed agent only, and only while the card lists
  `uploads/v1` and `thread-tools/v1` now. A dispatcher's per-delegation budget lives in memory, so the tool counts the job's files and bytes off the log (each content once) and the
  dispatcher counts again when the reference arrives.
- **`expiresAt`** is an RFC 3339 instant, the slot's life being `artifacts.upload.ttlSecs`.

**Errors** are tool errors (`isError: true`), never a protocol error, with a code in the text:

| Code | When |
|---|---|
| `not_activated` | No message of this task activated the extension: the deployment offers none, or the agent's live card no longer lists `uploads/v1` and `thread-tools/v1`. |
| `too_large` | `size` over `maxBytes`. |
| `over_limit` | The job's file count or bytes (the existing limits, counting uploaded files) would be exceeded. |
| `unsupported` | The store cannot presign. |
| `bad_request` | A member is missing or malformed. |
| `caller_not_allowed` | The caller is an asked agent. |
| `task_over` | *As built, not in the first text.* The thread's task is over: the thread is finished, or the token belongs to an earlier job. |
| `unavailable` | *As built.* The thread, the registry, the store or the agent's card could not be read now; try again. (A card that cannot be read is not a card that says no: it is this, not `not_activated`.) |

## More of this page

These sections are on pages of their own:

- [4. The artifact that names the upload](uploads-v1/4-the-artifact-that-names-the-upload.md#4-the-artifact-that-names-the-upload)
- [5. Limits and configuration](uploads-v1/4-the-artifact-that-names-the-upload-6.md#5-limits-and-configuration)
- [6. Security](uploads-v1/4-the-artifact-that-names-the-upload-7.md#6-security)
- [Downloads (A1)](uploads-v1/downloads-a1.md#downloads-a1)
- [Conformance](uploads-v1/downloads-a1-8.md#conformance)
- [What is left](uploads-v1/downloads-a1-10.md#what-is-left)
- [Verified and unverified](uploads-v1/verified-and-unverified.md#verified-and-unverified)
