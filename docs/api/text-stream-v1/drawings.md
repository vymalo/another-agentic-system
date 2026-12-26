# Text stream: drawings

Part of [text stream (v1)](../text-stream-v1.md). An agent can send an interface **while its model is still writing it**. The person sees the first blocks early, and tables and cards grow entry by entry.

**Status:** built in the orchestrator, and in Adam since v0.46.0, the pinned version. *Verified 2026-12-26* with a scripted model: one `show` call reached the AG-UI stream as three early surfaces and the whole one. A local agent in the orchestrator's process sends no drawings.

A drawing is a stream with `"kind": "a2ui"`. Its whole text is **lines**. Each line is one A2UI v1.0 message as JSON and ends with a line feed:

```text
{"version":"1.0","createSurface":{"surfaceId":"show-c1","catalogId":"…"}}
{"version":"1.0","updateComponents":{"surfaceId":"show-c1","components":[{"id":"root",…}]}}
```

| Rule | Meaning |
|---|---|
| First line | One `createSurface`. |
| Later lines | `updateComponents` for the same surface. A component said again replaces the one with its `id`. |
| Whole surface | Sent as the A2UI artifact, as always, with the **same `surfaceId`**. It takes the drawing's place. |
| `lastChunk` | The drawing is complete. The artifact follows. |
| `abandoned` | No surface follows. The screen takes the drawing away. |

## In the orchestrator

- It relays the pieces like those of a reply ([relay](relay.md)). It logs nothing of a drawing.
- It checks each line as it checks an artifact's messages. A line that fails ends the drawing.
- A drawing grows to 64 KiB, the size of one payload in the log. The artifact brings the rest.
- In AG-UI a drawing is a [live surface](../agui/words/live-drawing.md).

**Version skew.** A reader that does not know this kind ignores the chunks and shows the artifact. Agents and orchestrator can roll out in any order.
