# Event transcripts: basic runs

Part of [golden event transcripts](../README.md).

| File | Script (first word of the message) | Ends in |
|---|---|---|
| `echo.events.json` | `echo`: working, artifact with the PR link, completed | `done` |
| `ask.events.json` | `ask`, then the answer `main`: blocked, resumed on the same task | `done` |
| `cancel.events.json` | `slow`, then Cancel | `cancelled` |
| `fail.events.json` | `fail`: `agent_status: failed` with `detail`, no `error` event | `failed` |
| `talk.events.json` | `talk`: status text, one final `agent_message`, the artifact | `done` |
| `file.events.json` | `file make a chart` (ADR 0032): an artifact whose only part is a PNG (A2A `raw` with `mediaType`, `filename`). The artifact store keeps the bytes; the log holds `file: {sha256, size, filename}` and the sniffed `mimeType`, no byte | `done` |
| `release.events.json` | `echo` with release `staging`: the revision on every agent actor | `done` |

More: [follow-ups, titles and catalog](transcripts-followups.md).
