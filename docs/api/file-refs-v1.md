# A person's files by id (v1)

- **Status:** ⚠️ partial · The orchestrator's A2A adapter and its client of the embedded engine send the parts, on a new message and on a steer. Both are tested against the in-process fake agent and the engine (2026-12-10). No remote agent lists the extension yet. The application sends the parts of a message that the run route takes, behind `chat.parts`, which is on by default ([`message-parts-v1.md`](message-parts-v1.md)).
- **What it covers:** the data parts and the files of a person's message, on a new message and on a steer.
- **Decided in:** [ADR 0128](../architecture/09-architecture-decisions.md), amended.
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

A person may attach a small piece of JSON or a file to a message. The orchestrator sends the agent **the id of each file**. It never sends a link, and it never sends the bytes. The agent names the id to the model gateway, which reads the file for the person's account.

## The card

An agent that takes files lists the extension in its card. It has no `params`.

```json
{
  "capabilities": {
    "extensions": [{ "uri": "https://agents.vymalo.com/a2a/extensions/file-refs/v1" }]
  },
  "defaultInputModes": ["text/plain", "image/*", "application/pdf"]
}
```

The orchestrator reads the card for every message and remembers nothing ([ADR 0008](../architecture/09-architecture-decisions.md)).

| Part | The card MUST list |
|---|---|
| a data part | its media type in `defaultInputModes` |
| the answer to a question set (`application/vnd.vymalo.questions-answer+json`) | `questions/v1`, whatever its input modes ([questions/v1, section 6](questions-v1/2-answers-and-helpers.md#6-the-answer)) |
| a file | its media type in `defaultInputModes`, **and** `file-refs/v1` |

`defaultInputModes` lists a type when it holds the type, its `type/*` or `*/*`. Case and parameters after a `;` do not count.

## The message

The extension needs no activation. A message that carries a part holds, in this order:

1. the text part, as always;
2. one data part per file, of media type `application/vnd.vymalo.file-ref+json`;
3. one data part per data part of the person, of the media type the person gave.

A file reference is this object:

| Member | Meaning |
|---|---|
| `fileId` | `file-<thread>-<sha256>`: the thread the file was uploaded into and the SHA-256 of its content in 64 lower-case hex digits |
| `mediaType` | the type the server read from the bytes |
| `size` | the size in bytes |
| `filename` | the name the person gave it. Absent when there is none |

A2A 1.0 carries a data part as a protobuf `Struct`, so `size` arrives as a floating-point number such as `2048.0`. An agent MUST read it as a number, not as an integer.

A **steer** carries the same parts as a new message does. The agent's card is read for it as for any message. While a job runs, the application reads the live card **before it writes** a message that carries parts. A steer an agent cannot take is refused with `422` and nothing is written. The person keeps the message and its files. A card that lists no input modes at all is not judged here. It is unknown, not "none", and the send decides as it always did. A **Stop & send** carries words only: a run that makes one and names parts is refused with `422` ([message parts](message-parts-v1.md#refusals)).

## Refusals

The orchestrator sends a message whole or not at all. One part that the card does not take refuses the message with `unsupported`. Nothing goes out. This holds when:

- the card does not list the type of a data part or of a file;
- a file goes to a card that does not list `file-refs/v1`;
- the message is not text (a session start, a session close or an A2UI action).

The same rules hold on the compact signed wire. The parts go in the input's `message.parts` as A2A JSON.

The error says which rule failed. It never names a file, an id or a type of the person's.

## What the orchestrator does not do

- It reads no file and makes no link for a part.
- It writes no id or name in a log. A log line holds counts only.
- It does not check that the file exists. The application does that before it commits the message.

## See also

- [Attachments, the message side](attachments/the-message-side-planned.md)
- [The extensions index](extensions.md)
- `orchestrator/crates/agent-a2a/src/parts.rs` and `orchestrator/crates/agent-a2a/tests/parts.rs`
