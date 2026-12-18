# Golden event transcripts: Connect streams, part 3

Part 3 of [Golden event transcripts: Connect streams](connect-streams.md).

| File | Thread | What the viewer reads |
|---|---|---|
| `connect-verify-verifier-red.agui.json` | the same, against a verifier that never passes | three attempts and three verifier subagents, ending in `RUN_ERROR` `checks_failed` |
| `connect-ci.agui.json` | `verify-ci fix the login` under a CI gate, a red report then a green one | the replay of one run across two attempts with a `vymalo.ci` card for each report |
| `connect-cursor.agui.json` | `gate hold`, the client held log event 2 and reconnects with `Last-Event-ID: 2` | the **preamble** (`RUN_STARTED` of the same run, `SUBAGENT_STARTED`, `STATE_SNAPSHOT`, none with an `id:`), then the rest of the run |
| `connect-title.agui.json` | `echo hi`, finished, then renamed `Fix the build` | the replay of the run, every snapshot of it saying the title the thread has now, then the rename's own run: `RUN_STARTED`, `STATE_SNAPSHOT`, `RUN_FINISHED` with nothing between |

Next: [part 4](connect-streams-4.md).
