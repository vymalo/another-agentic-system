# A2A extension: uploads (v1): 4. The artifact that names the upload

This page is part of [A2A extension: uploads (v1)](../uploads-v1.md).

## 4. The artifact that names the upload

An A2A artifact with a part that carries **no `raw` and no `url`**: `filename`, `mediaType` and `metadata` under the URI with the `uploadId`. The dispatcher reads it like
the `File` update of [ADR 0032](../../architecture/09-architecture-decisions.md) (decision 6), except that it first checks the MAC, then the object:

1. `HEAD` the key: the size and the checksum are those declared. Otherwise the turn says "the file could not be kept" (an `error` event, retryable: false), and the object is deleted (see *Deletion* below).
2. A ranged `GET` of the first bytes, for the sniffed type (an image must agree with its magic bytes), as for inline bytes.
3. The artifact is committed with `file:{sha256, size, filename}`. The log never holds the bytes.

An `uploadId` that is not this thread's and job's MAC, or is expired when the object arrived, is the same error.

*As built:*

- **The part is a `data` part.** The A2A library the orchestrator reads with (`a2a-lf`) refuses a part that holds none of `text`, `raw`, `url` and `data`, so an empty part cannot be sent.
  The agent sends `data: {}` (ignored) with `filename`, `mediaType` and `metadata[<URI>].uploadId`. A part whose metadata names no upload, or an id that is not a string of 1 to 1024 bytes,
  is an ordinary `data` part. One update per part, under the key `a2a:<task>:artifact:<id>:upload:<i>`.
- **Order of the checks**, each failure the same error and the turn going on: the id is this deployment's and names this thread and this job; its size is within `artifacts.upload.maxBytes` and the job has room
  (a content already kept costs nothing); the object exists; its content is the key's hash (the checksum the store gives, else the object read once and hashed as it streams, never held); its size is the
  declared one; it arrived before the URL stopped working (30 s of clock skew allowed; a store that does not say when the object arrived, or says it badly, cannot show that, so once the URL's life and the skew have passed it is refused: the check fails closed); for an image type, its first 4096 bytes are that image.
- **Deletion.** The bucket cannot hold an agent to the size it declared (`content-length` is among the headers a presigned `PUT` cannot sign), so the declared size, `artifacts.upload.maxBytes` and
  the job's limits are enforced **here, after the object is in the bucket**. An object whose reference is refused once the id has been read is therefore deleted, whatever the reason: its content is not
  the key's hash, its size is not the declared one, it arrived late, an image that is not the image it says, or the file is over `maxBytes` or the job's limits. Two things keep an object: a file
  of the thread already uses the key (this delegation has kept the content, or the thread's log holds an artifact with that hash, put inline earlier or by an earlier slot, and that reference must go on
  working; a log of 2000 or more artifacts, which is not read whole, counts as holding it), and a log that cannot be read. Keys are per thread, `threads/<thread>/<hash>`, so nothing outside the thread is
  touched. An id that opens nothing, an object that is not there and a store that fails while the object is read delete nothing. (The first build kept every object whose content was the key's hash;
  that left the bytes of a lied size outside every limit.)
- **The type is the one the object was put with**, the signed `content-type`; the sniff only validates an image type.
- **An asked agent's artifact** that names an upload is the same refusal (it was never offered the extension).
- A deployment with no `artifacts.upload`, or a store that cannot presign, keeps nothing and says the same.

## 5. Limits and configuration

| Key | Default | Meaning |
|---|---|---|
| `artifacts.upload.maxBytes` | none (the extension is off) | The most one uploaded file may be, 1 byte to 5 GiB (S3 takes one `PUT` up to that; a multipart upload is not proposed), and not above `artifacts.maxPerJobBytes`, whose own ceiling is 4 GiB: **the effective ceiling is 4 GiB**. |
| `artifacts.upload.ttlSecs` | `300` | The life of a slot's URL, 30 to 3600. |
| `artifacts.maxPerJobBytes`, the 50 files | `100 MiB`, 50 | Uploaded files count. A deployment that wants a gigabyte raises the first (it allows up to 4 GiB). |
| `artifacts.s3.publicEndpoint` | none | The host of every presigned URL: `https`, or `http` when `server.environment` is not `production`. Without it nothing is presigned. |

The section `artifacts.upload` is refused (exit 78, naming the key) unless the store is `s3` with a `publicEndpoint`, `threadTools.url` and `threadTools.secret` are set and the thread-tools surface is mounted.
Both keys are in [`config.md`](../config.md) and the schema.

## 6. Security

- A URL opens **one key, one method, for minutes**; the signature binds the checksum and the type. The agent holds no store credential.
- The key is the content's hash: a second `PUT` writes the same bytes. An object nobody names is an orphan, found by the sweep of open question 46 (not built).
- **The size cap is checked after the fact.** `artifacts.upload.maxBytes` and the job's byte limit bind the *declared* size at `request_upload` and again when the reference arrives; the bucket binds neither,
  because `content-length` cannot be signed. An agent can ask for a slot of 1 byte for the hash of a 4 GiB blob and `PUT` the blob: the checksum matches and the bucket takes it. The ingest then
  refuses the reference (the size is not the declared one) and deletes the object, but until then the bucket holds the bytes, and **for good if the agent never names the `uploadId`** (the only thing that
  triggers the check). Nothing bounds how many slots a job may ask for either: the tool counts what the job has *kept*, not the slots outstanding, so a job can have any number of slots open for their
  few minutes. **A bucket quota, or the orphan sweep of open question 46 (not built), is required before uploads are enabled outside a development stack.**
- **A deleted thread (ADR 0043) is not a closed door for a URL that is still valid.** The deletion removes the folder `threads/<deleted>/`, but a presigned URL issued before it works until it expires
  (`artifacts.upload.ttlSecs`, 300 by default) and can write `threads/<deleted>/<hash>` again, with nobody to name it. The orphan sweep must therefore cover keys of threads that no longer exist, not only
  keys of live threads that nothing references.
- The bucket is reached through the public files host, so what sits in front of RustFS limits what reaches it: the chart's Caddy proxy (`rustfs.ingress`, step 6c) routes only `/<bucket>/[<prefix>/]threads/<uuid>/<sha256>` (the path decoded once, not cleaned, and a path with any `%` in it is refused), only `GET`, `HEAD` and `OPTIONS` (and `PUT` only while `artifacts.upload` is on), only a query with a signature
  and nothing but the members the presigner writes, and never an `Authorization` header or the forwarding headers a hop adds. A `PUT` is held to `artifacts.upload.maxBytes` as far as a proxy can: a *declared* length over it is a 413 before anything reaches RustFS,
  a *chunked* body over it is cut after at most `maxBytes` has reached RustFS, and a `GET` or `HEAD` body is cut at one byte
  ([ADR 0058](../../architecture/09-architecture-decisions.md), A5 and the 6c amendment;
  the chart's section is [The files host](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-files-host-adr-0058)). A deployment that reaches the bucket another way (`artifacts.s3.publicEndpoint` of its own) must put the same limits there.
- Only the person's thread can name an upload: the MAC binds the thread and the job.
- Downloads are **not** part of this extension: the file routes stay the authorization point and redirect to a presigned `GET` (same ADR; [below](downloads-a1.md#downloads-a1)).
