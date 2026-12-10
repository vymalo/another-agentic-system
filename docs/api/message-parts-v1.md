---
sidebarTitle: "Message parts (v1)"
---

# Message parts (v1): data and files on a run

- **Status:** ⚠️ partial · Built and tested against the in-process fake agent (2026-12-06). The setting `chat.parts` is **on by default** (2026-12-06): a deployment that sets it to `false` refuses a part. It stays partial: no `dev/` scenario has run it against the pinned real agent image.
- **What it covers:** how a client puts small JSON data and uploaded files into a message on the run route. It also covers how a client learns which agents take them.
- **Decided in:** [ADR 0128](../architecture/09-architecture-decisions.md), amended.
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

A person may attach a small piece of JSON, or a file, to a message. A file is **uploaded first** ([`files.md`](files.md)) and then **named by its id**. The run never carries bytes, and an answer never holds a link.

## The members

A run names its parts in `forwardedProps["vymalo.parts"]` of the run input ([`agui.md`](agui.md)). The member is an array of at most 16 parts, in the order the person gave them. `null`, an empty array and an absent member all mean no parts.

```json
{
  "threadId": "0190c0de-0000-7000-8000-000000000001",
  "runId": "run-1",
  "messages": [{ "id": "m-1", "role": "user", "content": "What is on these pages?" }],
  "forwardedProps": {
    "vymalo.parts": [
      { "kind": "data", "mediaType": "application/vnd.pages+json", "data": { "pages": [1, 2] } },
      { "kind": "file", "fileId": "file-0190c0de-0000-7000-8000-000000000001-1f0f…64 hex digits…" }
    ]
  }
}
```

| Part | Members | Rule |
|---|---|---|
| data | `kind: "data"`, `mediaType`, `data` | `mediaType` is `application/json` or `application/<x>+json`. `data` is a JSON object of at most 8 KiB, and the data parts of a message hold at most 32 KiB together |
| file | `kind: "file"`, `fileId` | `fileId` is the id `POST /api/files/{threadId}` answered. It names the thread, so the file MUST have been uploaded for the thread the run is for |

The orchestrator takes **no other member**. A file part with a size, a type, a name or a link is refused. The server reads what a file is from the person's own files, so a client cannot claim it. A message holds at most 10 files of at most 10 MiB each, and 100 MiB together. The text of the message stays in `messages`, as it always did. A part never changes it.

The prompt signature covers `forwardedProps` as the client sent it, so it covers the ids and the data.

## The setting

`chat.parts` ([`config.md`](config.md)) is `true` by default. A deployment may set it to `false`. While it is `false`:

- a run that names at least one part is refused with `422` and the code `parts_unavailable`. Nothing is written, and nothing goes to an agent;
- a run that names none is the run it always was;
- an agent's input modes are listed as below.

A client SHOULD read the agent's capabilities before it offers a part, as below.

## What an agent takes

An agent takes a file only when its card lists the extension [`file-refs/v1`](file-refs-v1.md). Its `defaultInputModes` then say which types. The orchestrator reads the card for every request and remembers nothing.

The listing of agents and the capabilities of one agent say the same thing:

| Where | Member | Present when |
|---|---|---|
| `listAgents` (`GET /api/agents`), each agent | `inputModes`: an array of media types, as the card wrote them | the card lists `file-refs/v1` |
| `getAgentCapabilities`, `custom` | `vymalo.inputModes`: the same array | the card lists `file-refs/v1` |
| `getAgentCapabilities`, `custom` | `vymalo.partLimits`: `{maxParts, maxFiles, maxDataPartBytes, maxDataBytes, maxFileBytes, maxFilesBytes}` | `chat.parts` is `true` (the default) |

A client MUST treat a missing member as "no": an agent without `inputModes` takes no file, and a deployment without `vymalo.partLimits` takes no part. An older orchestrator lists neither.

A type is listed when the card holds it, its `type/*` or `*/*`. A client SHOULD offer a file only when its type is listed. The orchestrator checks it again when it sends the message, and a file the card does not list refuses the message with `unsupported`.

## What the message shows

The `TEXT_MESSAGE_START` of the person's message holds `metadata["vymalo.parts"]`, the parts in their order:

```json
[
  { "kind": "data", "mediaType": "application/vnd.pages+json", "data": { "pages": [1, 2] } },
  { "kind": "file", "fileId": "file-…", "size": 1234, "mediaType": "image/png", "filename": "shot.png" }
]
```

A file part says its id, and the size, the type and the name the orchestrator kept. `filename` is absent when the person gave none. The member is absent when the message has no part. The event log keeps the same references, never bytes.

A **reader of a shared thread** is shown the words and none of the parts. A fork copies the files its messages name, with the thread.

## Refusals

Each refusal comes before the stream. Nothing is written.

| Status | Code | When |
|---|---|---|
| 400 | | `vymalo.parts` is not an array of parts of the shapes above, holds more than 16, or a part breaks a limit (a data part that is not an object, too large, or of another media type; more files, or larger files, than a message may hold; a file named twice) |
| 400 | | the run also makes a fork (`vymalo.fork`): a fork's first message holds words only. Send the parts in the message after it |
| 422 | `parts_unavailable` | the deployment set `chat.parts` to `false` |
| 422 | | a file is not one of the person's files for this thread. The answer is the same for another person's file, another thread's file and a file that does not exist |
| 422 | | a job runs, and the live card of the agent does not take a part of the message (no `file-refs/v1`, or a type its input modes do not list; a card with no input modes at all is not judged here). The answer says which rule failed and names no file or type. The rule is the one the send applies, so the message is refused now and not after the turn |
| 422 | | the run is a message that stops the run before it. It holds words only, so its parts would be lost. Send the parts once that run has ended |

A retry of a message the log already holds attaches to it, as every retry does. Its parts are the log's, and the retry's own are not read again.

Only the thread's own person can name a file. The check runs again when the message is written, with the limits, so a surface cannot skip it.

## See also

- [`files.md`](files.md): the upload routes that give a file its id.
- [`file-refs-v1.md`](file-refs-v1.md): what the agent is sent.
- [`agui.md`](agui.md): the run route.
