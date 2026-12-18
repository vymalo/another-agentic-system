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

The [stream rules](6-reasoning-rules.md).
