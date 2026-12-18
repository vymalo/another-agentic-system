# Text stream: 6. Reasoning

Part of [text stream (v1)](../text-stream-v1.md).

A model in thinking mode writes its reasoning before its answer ([ADR 0044](../../architecture/09-architecture-decisions.md), agent side adam-rs ADR 0020). An agent that lists this extension can send it as chunks of its own stream. The shape is that of [section 3](../text-stream-v1.md#3-chunks), with one more metadata member:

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

- **A stream of its own.** The `artifactId` is unique in the task and never a reply's (adam-rs: `<run>-r<turn>-<hex8>`, a reply's is `-m`). `name` is `"reasoning"` and is not read. `offset`, `abandoned`, the one text part, `append` and `lastChunk` are as for a reply.
- **Before the words.** End the reasoning stream (`lastChunk: true`) before the first chunk of the same turn's words or of a tool call. End it `abandoned: true` when the model fails.
- **No whole text.** No status message states a reasoning stream whole. It is transient like every chunk. It is not in `GetTask` artifacts and not replayed on resubscribe. It is never in the answer text, `turn_output`, a step's output or a message.

How the orchestrator [handles it](reasoning-in-the-orchestrator.md).
