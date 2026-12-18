# Text stream: checked against

Part of [text stream (v1)](../text-stream-v1.md).

**The A2A specification** (sections 3.5.2, 4.1.7, 4.2.2):

- A `TaskArtifactUpdateEvent` has `taskId`, `contextId`, `artifact`, `append`, `lastChunk` and `metadata`. An `Artifact` has `artifactId` (unique within a task), `name`, `description`, `parts` (at least one), `metadata` and `extensions`.
- Events are delivered in the order generated and never reordered, so chunks arrive in order on one connection. A receiver that joins later has a gap.
- Extensions are declared in the card and activated by the `A2A-Extensions` header (see [steps](../steps-v1/3-the-report.md)).

**This repository's tests:**

- The adapter maps a valid chunk to a live piece that is never assembled or turned into an artifact, and an invalid one to the plain artifact it was. It activates the extension only for an agent whose live card lists the exact URI (`crates/a2a-mapping`, `crates/agent-a2a/tests/text_stream.rs`).
- The real stack relays the pieces to a second replica sharing the database and logs one message (`crates/e2e/tests/live_text.rs`).
- The `a2a-lf` 0.3.1 SDK returns a number in `metadata` as a float (`10` reads as `10.0`), because A2A metadata is a protobuf `Struct`. The orchestrator accepts a whole number either way and rejects a fraction, a negative, or one above 2^53.

**Not checked:** how an A2A server other than that SDK counts `offset` bytes for text it normalises (the contract says UTF-8 bytes of the text as sent).
