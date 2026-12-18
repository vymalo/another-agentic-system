# Window tools and frames

Four built-ins of [`thread-tools/v1`](../thread-tools-v1.md), served by the orchestrator (ADR 0092 decision 2), listed to a thread's **main caller** only.

| Tool | Input | Answer |
|---|---|---|
| `window_open` | `{"url": "http://127.0.0.1:5173/", "label": "the dev server"}` | `{"window": "w-3f2a", "frame": {…}}` |
| `window_look` | `{"window": "w-3f2a"}` | `{"frame": {…}}`, or `{"frame": null, "state": "closed"}` for an expired window |
| `window_act` | `{"window": "w-3f2a", "actions": [{"click": {"x": 120, "y": 48}}, {"type": {"text": "hello"}}]}` | the frame after the actions. Over `MAX_ACTIONS_PER_CALL` is `invalid`, never a truncation |
| `window_close` | `{"window": "w-3f2a"}` | `{"closed": true}`; **idempotent**, an unknown id is `closed: false` |

The URL is checked before anything fetches it (ADR 0046): **private, loopback and link-local addresses are refused**. `127.0.0.1` is accepted only when the adapter captures **inside the run** (ADR 0092 decision 5a), a property of the adapter, not the caller.

## A frame

```json
{ "mediaType": "image/png", "width": 1280, "height": 800, "scale": 1, "url": "artifact:<id>", "at": "2026-11-24T20:15:04Z" }
```

The bytes are an **artifact** ([ADR 0032](../../architecture/09-architecture-decisions.md)): handed over by reference, cut at `MAX_FRAME_BYTES`, never inlined into a message or a step.
