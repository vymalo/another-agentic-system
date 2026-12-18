# Golden event transcripts: The event transcripts

This page is part of [Golden event transcripts](../README.md).

## The event transcripts

| File | Agent script (first word of the message) | Ends in |
|---|---|---|
| `echo.events.json` | `echo`: working, artifact with the PR link, completed | `done` |
| `ask.events.json` | `ask`, then the answer `main`: blocked, resumed on the same task | `done` |
| `cancel.events.json` | `slow`, then Cancel | `cancelled` |
| `fail.events.json` | `fail`: `agent_status: failed` with `detail`, no `error` event | `failed` |
| `talk.events.json` | `talk`: status text, one final `agent_message`, the artifact | `done` |
| `file.events.json` | `file make a chart` on the fake agent (ADR 0032): an artifact whose only part is a PNG (an A2A `raw` part with `mediaType` and `filename`); the worker keeps the bytes in the artifact store and the artifact holds `file: {sha256, size, filename}` and the sniffed `mimeType`, no byte of the file | `done` |
| `release.events.json` | `echo` with release `staging`: the revision on every agent actor | `done` |

Next: [part 2](the-event-transcripts-2.md).
