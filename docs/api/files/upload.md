# Person files: upload

Part of [Person files (v1)](../files.md).

```
POST /rpc/procedure.uploadFile        Content-Type: application/cbor
{ threadId, data: <the bytes>, mediaType?, filename? }
```

| Part | Rule |
|---|---|
| `threadId` | A thread of the caller's, or one this orchestrator does not hold (a device keeps its own threads). Another person's thread is `404`. |
| `data` | `Bytes`, at most 10 MiB, a hard ceiling; `artifacts.maxFileBytes` may lower it, never raise it. Checked before anything is put. |
| `mediaType` | Optional, one `type/subtype` else `400 bad_media_type`. A hint only. |
| `filename` | Optional, cleaned to one plain name; one that cleans to nothing is `400 bad_filename`. |
| permission | `thread.write`; the caller's identity, else `unauthenticated`. |

## The type comes from the bytes

The client's type never decides.

- An image is the image its first bytes say. A PDF starts with `%PDF-`. A voice note is `audio/ogg`: an Ogg stream whose first page holds Opus or Vorbis, whatever name or type was declared. An Ogg stream of another codec is `application/octet-stream`. The orchestrator keeps the note and serves it back. When a message that names the note goes to the agent, the orchestrator also decodes the note to WAV. It asks the model gateway for the note's words. The agent gets the words beside the file, which stays attached. This is [`tasks.transcription`](../config/agents/suggestions-and-ui.md): on by default, 10 MiB and two minutes at most, billed for each call. A note it cannot transcribe goes to the agent as the file alone, with a note saying so.
- Text is UTF-8 with no NUL byte. It is `text/plain`, or `text/markdown` or `text/csv` when the client or the name says so. It is `application/json` when it parses as JSON and one of them said so.
- Anything else is `application/octet-stream`, whatever was declared.

A script sent as `application/pdf` is plain text; a binary sent as `image/png` is `application/octet-stream`.

## The answer

```json
{"fileId": "file-6a1c…-1f0f…", "sha256": "1f0f…64 hex…", "size": 1234,
 "mediaType": "image/png", "filename": "dot.png"}
```

The same bytes sent twice to one thread are one file with one id, so a retry after a lost answer is safe.
