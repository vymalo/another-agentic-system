# Text stream: 6. Reasoning, part 2

Part 2 of [Text stream: 6. Reasoning](6-reasoning.md).

- **A stream of its own.** The `artifactId` is unique in the task and never a reply's (adam-rs: `<run>-r<turn>-<hex8>`, a reply's is `-m`). `name` is `"reasoning"` and is not read. `offset`, `abandoned`, the one text part, `append` and `lastChunk` are as for a reply.
- **Before the words.** End the reasoning stream (`lastChunk: true`) before the first chunk of the same turn's words or of a tool call. End it `abandoned: true` when the model fails.
- **No whole text.** No status message states a reasoning stream whole. It is transient like every chunk. It is not in `GetTask` artifacts and not replayed on resubscribe. It is never in the answer text, `turn_output`, a step's output or a message.

How the orchestrator [handles it](reasoning-in-the-orchestrator.md).
