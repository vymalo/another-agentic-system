# Text stream: 6. Reasoning, the stream rules

Part of [Text stream: 6. Reasoning](6-reasoning.md).

- **A stream of its own.** The `artifactId` is unique in the task and never a reply's (adam-rs: `<run>-r<turn>-<hex8>`; a reply's ends `-m`). `name` is `"reasoning"` and is not read. `offset`, `abandoned`, the one text part, `append` and `lastChunk` are as for a reply.
- **Before the words.** End it (`lastChunk: true`) before the first chunk of the same turn's words or of a tool call. End it `abandoned: true` when the model fails.
- **Never stored as text.** No status message states it whole. It is transient like every chunk. Not in `GetTask` artifacts, not replayed on resubscribe, never in the answer text, `turn_output`, a step's output or a message.

How the orchestrator [handles it](reasoning-in-the-orchestrator.md).
