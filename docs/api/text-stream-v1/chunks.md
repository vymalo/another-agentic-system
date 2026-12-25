# Text stream: chunks

A chunk is a `TaskArtifactUpdateEvent` whose artifact belongs to a stream:

```json
{"taskId": "task-1", "contextId": "ctx-1",
 "artifact": {
   "artifactId": "run-9-m2-a1b2c3d4",
   "parts": [{"text": "onacci "}],
   "metadata": {"https://agents.vymalo.com/a2a/extensions/text-stream/v1": {"offset": 3}}
 },
 "append": true, "lastChunk": false}
```

| Member | Meaning |
|---|---|
| `artifact.artifactId` | Required. The **stream id** `S`: 1 to 128 printable bytes, unique in the task. Also the id of the message the log will hold. |
| `artifact.parts` | Required. **Exactly one** text part, the piece. It may be empty on the last chunk. |
| `metadata[URI].offset` | Required. The **UTF-8 byte offset** of the piece in the whole text: 0, then the sum of the earlier pieces. A non-negative whole number. |
| `metadata[URI].kind` | `"reasoning"` for the model's reasoning, `"a2ui"` for a [drawing](drawings.md), absent for a reply. Any other value: the chunk is ignored. |
| `metadata[URI].abandoned` | `true` on the last chunk when the generation failed: **no whole text follows**. |
| `append`, `lastChunk` | A2A's own: `false` on the first chunk, `true` on the last. |

- A chunk that does not validate is read as a plain A2A artifact chunk (fail closed).
- Chunks come in order and are contiguous. A piece at the wrong offset is an overlap (dropped) or a gap (lost).
- Agents SHOULD send at most one chunk per 100 ms or 200 bytes.
- **Chunks are transient.** They are never in `GetTask` artifacts and are not replayed on resubscribe. Read the whole text instead.
