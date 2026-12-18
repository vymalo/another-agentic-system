# A2A extension: text stream (v1): 6. Reasoning

This page is part of [A2A extension: text stream (v1)](../text-stream-v1.md).

## 6. Reasoning

*Added 2026-10-05, [ADR 0044](../../architecture/09-architecture-decisions.md); the agent side is adam-rs
ADR 0020.* A model in thinking mode writes its reasoning before its answer. An agent that lists this extension can send it as
chunks of **its own stream**, in the shape of [section 3](../text-stream-v1.md#3-chunks) with one more member in the metadata entry:

```json
{"taskId": "task-1", "contextId": "ctx-1",
 "artifact": {
   "artifactId": "run-9-r2-a1b2c3d4",
   "name": "reasoning",
   "parts": [{"text": "I should write the iterative version, "}],
   "extensions": ["https://agents.vymalo.com/a2a/extensions/text-stream/v1"],
   "metadata": {"https://agents.vymalo.com/a2a/extensions/text-stream/v1": {"offset": 35, "kind": "reasoning"}}
 },
 "append": true,
 "lastChunk": false}
```

- **A stream of its own.** Its `artifactId` is its own (adam-rs uses `<run>-r<turn>-<hex8>`, the reply's `<run>-m<turn>-<hex8>`), unique
  within the task, and never the id of a reply. `name` is `"reasoning"` (not read). `offset`, `abandoned`, the one text part, `append`
  and `lastChunk` are as for a reply.
- **Before the words.** The agent ends the reasoning stream (`lastChunk: true`) before the first chunk of the words of the same
  turn, or of a tool call, so the orchestrator's log holds the reasoning first. It ends `abandoned: true` when the model fails.
- **No whole text.** Nothing states a reasoning stream whole: no status message carries a `streamId` for it. Reasoning is **transient on the wire**, like every chunk: it is not in the
  `artifacts` of a `GetTask` and is not replayed to a client that resubscribes. It is never in the agent's answer text, its
  `turn_output`, a step's output or an A2A message's text.
- **What the orchestrator does.** It relays the pieces live like a reply's (section 5), on a lane of their own, so a viewer never shows
  them as the reply; and it **collects** them while they pass, and when the stream ends logs **one** `agent_reasoning` event
  `{messageId: <the stream id>, text, truncated?}` under the key `a2a:<task>:reasoning:<stream id>`. The text in the log is at most
  **32 KiB**; a longer reasoning is cut at a character and `truncated: true` says so, and so does one whose piece was lost or whose
  agent gave up. A stream whose first chunk (offset 0) the orchestrator did not see (a resubscribe after a drop) is relayed and
  **not** logged, and so is one that says nothing but blanks. In AG-UI it is the five `REASONING_*` events of
  [Reasoning](../agui/reasoning/outbound-log-event--ag-ui-continued.md#reasoning), not `TEXT_MESSAGE_*`.
- **Version skew.** A reader that does not know `kind` (the orchestrator before ADR 0044, or another client of this extension)
  reads a reasoning chunk as a chunk of a reply that nobody ever states, and may show it as the reply being written. **Deploy the
  orchestrator that reads `kind` first, the agents that send it after.** A reader that knows `kind` but gets a kind it does not
  know ignores that chunk: a kind added later is safe to send to it.
- **Privacy.** Reasoning can quote what the model read; the orchestrator treats it as working detail, shown to the thread's owner and to
  a reader that is allowed step inputs and outputs, not to a public reader by default ([ADR 0044](../../architecture/09-architecture-decisions.md)).

## Verified and unverified (2026-10-01)

*Verified 2026-10-01* against the A2A specification (<https://a2a-protocol.org/latest/specification/>, sections 3.5.2, 4.1.7
and 4.2.2):

- A `TaskArtifactUpdateEvent` has `taskId`, `contextId`, `artifact`, `append` ("if true, the content of this artifact should be
  appended to a previously sent artifact with the same ID"), `lastChunk` ("if true, this is the final chunk of the artifact")
  and `metadata`. An `Artifact` has `artifactId` ("must be unique within a task"), `name`, `description`, `parts` ("must
  contain at least one part"), `metadata` and `extensions` ("the URIs of extensions that are present or contributed to this
  Artifact").
- "All implementations MUST deliver events in the order they were generated. Events MUST NOT be reordered during
  transmission", and each stream of a task receives the same events in the same order: so a client may rely on chunks of a
  stream arriving in order on one connection, and a receiver that joins later simply has a gap.
- Extensions are declared in the card and activated by the `A2A-Extensions` header (see [`steps-v1.md`](../steps-v1/3-the-report.md#verified-and-unverified-2026-10-01)).

*Verified 2026-10-01, by this repository's tests:* the adapter maps a valid chunk to a live piece that is never assembled,
applied or turned into an artifact, and an invalid one to the plain artifact it was; a marked status to one message under
the stream's id and then the status, and a poll and a stream to the same keys (`crates/a2a-mapping`, unit tests); it activates
the extension on a send and a resubscribe only for an agent whose live card lists the exact URI (`crates/agent-a2a/tests/text_stream.rs`);
and the real stack relays the pieces to a second replica sharing the database and logs one message (`crates/e2e/tests/live_text.rs`).

*Verified 2026-10-01, by this repository's tests (the A2A SDK of `a2a-lf` 0.3.1 over real HTTP):* a number in `metadata` comes
out of the SDK as a float (`10` is read as `10.0`), because A2A's metadata is a protobuf `Struct`; the orchestrator therefore
accepts a whole number written either way, and rejects a fraction, a negative number or one above 2^53. The SDK's server
keeps each chunk as its own artifact in the stored task and sends them on as they come (`crates/agent-a2a/tests/text_stream.rs`).

*Unverified:* how an A2A server other than that SDK counts the bytes of `offset` for text it normalises (the contract says
UTF-8 bytes of the text as sent), and how much text per second a real model produces (the relay is bounded either way).
