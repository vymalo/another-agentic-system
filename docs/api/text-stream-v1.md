# A2A extension: text stream (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/text-stream/v1`
- **Status:** ✅ built · **contract accepted (2026-10-01, on the owner's delegation); the orchestrator's side is built (MVP
  slice 6: the A2A adapter that reads it, the relay between processes, and the AG-UI live frames), and so is the
  web's (the words growing on screen, [`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#live-text)).** The adam-rs side (an agent
  that streams the model's answer) is that repository's slice; see [`mvp.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/mvp.md#the-new-build-order). The owner may revisit anything here.
  **Amended (2026-10-05, [ADR 0044](../architecture/09-architecture-decisions.md)):** a chunk
  may say `"kind": "reasoning"` and then carries what the model *thought*, not what it said; see [section 6](text-stream-v1/6-reasoning.md#6-reasoning).
  Additive: a chunk with no `kind` is a reply, as before. **Roll the orchestrator out before the agents** (section 6).
- **Decided in:** [ADR 0027](../architecture/09-architecture-decisions.md); the optional-extension pattern is
  [ADR 0008](../architecture/09-architecture-decisions.md). It is the fifth extension of the orchestrator's
  own, beside `ui-catalog`, `thread-tools`, `steps` and `mentions` (the owner's default of 2026-10-01).
- **Defined by:** the orchestrator. **Used by:** agents that call a model and can say what it writes as it writes it
  (adam-coder and `adam-agent` first).

## Purpose

An agent's reply used to appear all at once, when the model had finished writing it, which can be a minute of
"working". This extension lets an agent send the reply **as it is written** and say **once** what the whole reply is, so
the orchestrator can show the words growing while the log still holds only the final text
([ADR 0027](../architecture/09-architecture-decisions.md)).

An agent that does not list the extension is unchanged: its reply arrives whole, as before. The rest of this page is for
agents that do, and for the orchestrator and the screens that serve them.

Facts about A2A are marked *verified* (with a date and a source) or *unverified*; see
[Verified and unverified](text-stream-v1/6-reasoning.md#verified-and-unverified-2026-10-01).

## Who does what

| Part | Does |
|---|---|
| **Agent** | Lists the extension in its card. Sends the reply as **chunks** (artifact updates, transient) and states the **whole text once** in a status message (durable). |
| **Orchestrator** | Reads the card on every send and activates the extension only for an agent that lists it. **Relays** the chunks to every process that serves a viewer, never stores them, and logs the whole text once, as an `agent_message` under the stream's id. |
| **Screen** | Shows the words as they come and replaces them by the final message when the log has it ([`agui.md`](agui/the-agent-s-words/the-agents-words-6.md#live-text)). |

## The flow

```mermaid
sequenceDiagram
  accTitle: Interaction: A2A extension
  accDescr: A sequence diagram, between Orchestrator (worker), Agent (card lists text-stream/v1), Event log, Other replicas (viewers).
  autonumber
  participant O as Orchestrator (worker)
  participant A as Agent (card lists text-stream/v1)
  participant L as Event log
  participant R as Other replicas (viewers)

  O->>A: message (A2A-Extensions: text-stream/v1)
  A-->>O: artifact chunk S, offset 0, "Fib" (append false)
  O-->>R: live piece S @0 (never stored)
  A-->>O: artifact chunk S, offset 3, "onacci " (append true)
  O-->>R: live piece S @3
  A-->>O: artifact chunk S, offset 10, "in Rust." (lastChunk)
  O-->>R: live piece S @10, the last
  A-->>O: completed, message "Fibonacci in Rust." + metadata {streamId S}
  O->>L: agent_message S "Fibonacci in Rust." (final), then agent_status completed
  L-->>R: the log's message completes the live one
```

A stream is in one of these, and the whole text is what ends it:

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: A2A extension
  [*] --> Streaming: first chunk (offset 0)
  Streaming --> Streaming: another chunk
  Streaming --> Ended: lastChunk: true
  Ended --> Persisted: a status message with {streamId} states the whole text
  Streaming --> Persisted: the status arrives before the last chunk
  Streaming --> Abandoned: lastChunk with abandoned: true (the generation failed)
  Persisted --> [*]: one agent_message in the log
  Abandoned --> [*]: nothing is logged for the stream
```

## 1. The card

The agent lists the extension in `capabilities.extensions`:

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/text-stream/v1",
 "description": "Streams its replies as they are written.",
 "required": false}
```

The orchestrator reads the card on **every send** and every resubscribe (never cached) and fails closed: the extension is
used when the URI is listed exactly (no other version, no trailing slash, no other case). It carries no `params`.

## 2. Activation

The orchestrator names the URI in the `A2A-Extensions` header of the requests that make an agent report, and in
`message.extensions` of the message, **only when the live card lists it**: `SendStreamingMessage` and `SubscribeToTask`
(a resubscribe after a dropped stream). An agent that streams only when activated sends no chunks to a plain client.

Chunks are read as **data** whether or not the request activated the extension, as steps are
([`steps-v1.md`](steps-v1.md#2-activation)): a chunk that validates is a chunk. The words that state a stream
([section 4](#4-the-whole-text)) are read the same way, so a stream, a resubscribe and a poll agree.

## 3. Chunks

A chunk is a `TaskArtifactUpdateEvent` whose **artifact** says it belongs to a stream:

```json
{"taskId": "task-1", "contextId": "ctx-1",
 "artifact": {
   "artifactId": "run-9-m2-a1b2c3d4",
   "name": "reply",
   "parts": [{"text": "onacci "}],
   "extensions": ["https://agents.vymalo.com/a2a/extensions/text-stream/v1"],
   "metadata": {"https://agents.vymalo.com/a2a/extensions/text-stream/v1": {"offset": 3}}
 },
 "append": true,
 "lastChunk": false}
```

| Member | Required | Meaning |
|---|---|---|
| `artifact.artifactId` | yes | The **stream id** `S`: 1 to 128 bytes, printable (no control characters), unique within the task. It is also the id of the message the log will hold. |
| `artifact.name` | no | `"reply"`. Not read. |
| `artifact.parts` | yes | **Exactly one** text part: the piece. It may be empty on the last chunk. |
| `artifact.extensions` | no | The URI, as A2A has artifacts say which extensions contribute to them. Not required for reading. |
| `artifact.metadata[URI].offset` | yes | The **UTF-8 byte offset** of the piece in the whole text of the stream: 0 for the first, then the sum of the lengths of the pieces before it. A non-negative whole number, written as an integer (an A2A SDK may hand it on as `10.0`: a whole number is read either way). |
| `artifact.metadata[URI].kind` | no | **`"reasoning"`** when the stream is the model's reasoning ([section 6](text-stream-v1/6-reasoning.md#6-reasoning)); absent for a reply. Any other value is a kind this reader does not know: the chunk is ignored (neither a reply nor a plain artifact). Added 2026-10-05. |
| `artifact.metadata[URI].abandoned` | no | `true` on the last chunk when the generation failed: the stream ends and **no whole text follows**. |
| `append` | A2A's own | `false` on the first chunk, `true` after. |
| `lastChunk` | A2A's own | `true` on the last chunk. |

- A chunk whose entry does not validate (no `offset` or one that is not a non-negative whole number, a stream id that is empty,
  too long or has control characters, not exactly one text part) is **not a chunk**: it is read as a plain A2A artifact
  chunk, as before the extension existed (fail closed).
- Chunks of one stream are sent in order and are contiguous. A receiver that sees a piece whose offset is not the end of
  what it holds treats it as an overlap (the repeated part is dropped) or a gap (something was lost).
- Agents SHOULD send a chunk at most every 100 ms or every 200 bytes, whichever comes first, and not one character at a
  time: the orchestrator merges what it gets, but the wire is the agent's.
- **Chunks are transient.** They are never in the `artifacts` of a `GetTask`, and an agent does not replay them to a
  client that resubscribes. A client that wants the reply after the fact reads the whole text ([section 4](#4-the-whole-text)).

## 4. The whole text

The agent states the whole text of a stream **once**, as a status message that carries, in the **message's `metadata`**,
under the URI:

```json
{"https://agents.vymalo.com/a2a/extensions/text-stream/v1": {"streamId": "run-9-m2-a1b2c3d4"}}
```

and **one text part**: the whole text, the concatenation of the stream's chunks. It goes on:

- a `working` status, for words written before a tool call (best effort: an agent that cannot say them there loses them
  from the log, and the screen shows them until the turn ends);
- the status that **ends the turn** (`completed`, `input_required` or `auth_required`) when the answer was streamed.
  This one is **durable**: it is what the log holds if every chunk was lost.

How the orchestrator reads a status whose message carries a valid marker (`streamId` of 1 to 128 printable bytes) and a
text that is not blank:

1. one `agent_message` `{messageId: S, text, final: true, purpose}`, under the key `a2a:msg:S` (so a replay, a
   resubscribe and a poll collapse into one), **then**
2. the status itself, as before: a `working` status has **no `detail`** (its words are the message), and a turn-ending
   status **keeps its `detail`** (an interrupt and the verifier's summary read it; the projection says words that equal the
   invocation's last final message only once).

A status that carries a step ([`steps-v1.md`](steps-v1/3-the-report.md#3-the-report)) is a step and its text is its label: the marker is
ignored. A marker that does not validate is ignored and the status is read as plain A2A.

**What the words are for** ([ADR 0031](../architecture/09-architecture-decisions.md)). The status the text is
stated on is what says it, so the agent sends nothing more: the orchestrator marks the `agent_message` `purpose:
"working"` when the status is `working`, and `purpose: "answer"` when it is `completed`, `input_required` or
`auth_required`. The words of any other status (a `failed` one) are not marked, and neither is a plain A2A `Message`.
An agent therefore chooses the status each stream is stated on with some care: the words before a tool call on a
`working` status, the reply that ends the turn on the status that ends it. A screen shows the answer in the
conversation and the working text with the steps ([`agui.md`](agui/the-agent-s-words/outbound-log-event--ag-ui-continued.md#the-agents-words)).

An agent that lists `thread-tools/v1` can also announce its answer with the [`turn_output`](thread-tools-v1/the-tools.md#turn_output)
tool. From then on the orchestrator writes **everything else the agent says in that turn as `working`**, whatever status
the stream was stated on, including the words of the status that ends the turn (they are kept, as working text), and does
not say the same words twice: an agent whose `completed` states the answer it announced is read once.

## 5. What the orchestrator does with a chunk

It never stores one. The worker that holds the agent's stream publishes each piece on the wakeup port to every process
([ADR 0027](../architecture/09-architecture-decisions.md)):

- at most every **100 ms** per stream (what arrived in between is merged), at once on the last chunk;
- every **second**, the whole text so far from offset 0 (up to 64 KiB), in pieces of at most 6 KiB, so a viewer that
  connects mid-stream, or lost a piece, has the text within a second;
- never for a stream whose text the log already has (the whole text was stated), and not for the verifier's.

A stream whose first chunk the orchestrator saw was not at offset 0 (a resubscribe after a drop) is relayed but not
refreshed: the orchestrator does not hold its beginning. The whole text, when the agent states it, is in the log either way.
A stream the agent abandons (`abandoned: true`) ends visibly on the screen and logs nothing.

In AG-UI the pieces are `TEXT_MESSAGE_*` frames with `metadata["vymalo.live"]` that are never resume points, merged by
message id with the log's final message: see [Live text](agui/the-agent-s-words/the-agents-words-6.md#live-text).

## More of this page

These sections are on pages of their own:

- [6. Reasoning](text-stream-v1/6-reasoning.md#6-reasoning)
- [Verified and unverified (2026-10-01)](text-stream-v1/6-reasoning.md#verified-and-unverified-2026-10-01)
