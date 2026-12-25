# What the orchestrator does with a chunk

It never stores one. The worker that holds the agent's stream publishes each piece on the wakeup port to every process ([ADR 0027](../../architecture/09-architecture-decisions.md)):

- at most every **100 ms** per stream (what arrived between is merged), at once on the last chunk;
- every **second**, the whole text so far from offset 0 (up to 64 KiB) in pieces of at most 6 KiB. A viewer that connects mid-stream, or lost a piece, has the text within a second;
- never for a stream whose whole text the log already has, nor for the verifier's.

A stream whose first chunk was not at offset 0 (a resubscribe after a drop) is relayed but not refreshed: the beginning is not held. The whole text is in the log either way. An abandoned stream ends visibly on the screen and logs nothing.

A **stopped** task never states its reply. So the worker keeps the words of a reply in memory, up to 256 KiB, until the agent states them. When the task ends as `canceled`, it logs them first, marked: [the words of a stopped reply](stopped.md).

In AG-UI the pieces are `TEXT_MESSAGE_*` frames with `metadata["vymalo.live"]`, never resume points, merged by message id with the log's final message ([live text](../agui/words/live-text.md#live-text)).
